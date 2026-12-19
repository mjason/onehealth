import BackgroundTasks
import HealthKit
import UIKit

struct Page {
  let batch: Batch
  let anchor: Data
  let more: Bool
}

struct ProgressState: Codable {
  let owner: UUID
  var cutoff = Calendar.current.date(
    byAdding: .day, value: -6, to: Calendar.current.startOfDay(for: Date()))!
  var anchors: [String: Data] = [:]
  var lastSuccess: Date?
  var lastCount = 0
  var hasReceived = false
  var log: [String] = []
  var fullHistory = false
  var imported: Set<String> = []
  var configured = false
  var automatic = true
  var selected = Channel.defaults
  mutating func record(_ text: String) {
    log.insert(Date().formatted(date: .abbreviated, time: .shortened) + "  " + text, at: 0)
    log = Array(log.prefix(15))
  }
  static var file: URL {
    URL.applicationSupportDirectory.appendingPathComponent("Bridge/state.json")
  }
  func save() throws {
    var dir = Self.file.deletingLastPathComponent()
    try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
    var attrs = URLResourceValues()
    attrs.isExcludedFromBackup = true
    try dir.setResourceValues(attrs)
    try JSONEncoder().encode(self).write(
      to: Self.file, options: [.atomic, .completeFileProtection])
  }
  static func read(_ owner: UUID) throws -> Self {
    if FileManager.default.fileExists(atPath: file.path) {
      let saved = try JSONDecoder().decode(Self.self, from: Data(contentsOf: file))
      if saved.owner == owner { return saved }
    }
    return Self(owner: owner)
  }
}

// Pages can be coalesced across metrics, but a checkpoint never outruns its
// server receipt. Retrying a lost acknowledgment replays the same HK UUIDs.
struct Pending {
  var batch = Batch()
  var anchors: [String: Data] = [:]
  var completed: Set<String> = []
  mutating func add(_ page: Page, key: String, history: Bool) {
    batch.samples += page.batch.samples
    batch.deleted += page.batch.deleted
    anchors[key] = page.anchor
    if history && !page.more { completed.insert(key) }
  }
  func acknowledged(_ current: ProgressState, post: (Batch) async throws -> Void) async throws
    -> ProgressState
  {
    if batch.count > 0 { try await post(batch) }
    try Task.checkCancellation()
    var next = current
    next.anchors.merge(anchors) { _, new in new }
    next.imported.formUnion(completed)
    return next
  }
}

@MainActor final class Bridge: ObservableObject {
  static let shared = Bridge()
  static let refreshID = "local.onehealth.personal.bridge.refresh"
  private let health = HKHealthStore()
  private var observers = [HKObserverQuery]()
  private var job: Task<Bool, Never>?
  private var delayed: Task<Void, Never>?
  private var completions = [() -> Void]()
  private var restored = false
  private let preference = "bridge.automatic"
  @Published private(set) var connection: Connection?
  @Published private(set) var state = ProgressState(owner: UUID())
  @Published private(set) var busy = false
  @Published private(set) var activity = ""
  @Published var notice: String?
  @Published var failure: String?
  @Published var backgroundWarning = false
  var channels: [Channel] { Channel.all.filter { state.selected.contains($0.id) } }
  var completeCount: Int { channels.filter { state.imported.contains("history/" + $0.id) }.count }
  var ready: Bool { connection != nil && state.configured }
  func restore() {
    guard !restored else { return }
    guard UIApplication.shared.isProtectedDataAvailable else {
      // A cold launch can precede protected-data availability. Keep the
      // fallback wakeup without touching the Keychain or querying HealthKit.
      if UserDefaults.standard.bool(forKey: preference) { schedule() }
      return
    }
    do {
      if let link = try Vault.read() {
        state = try ProgressState.read(link.id)
        connection = link
        observe()
      }
      restored = true
    } catch { failure = error.localizedDescription }
  }
  func pair(_ code: PairCode) async {
    guard !busy else { return }
    busy = true
    activity = "正在验证服务器"
    failure = nil
    defer {
      busy = false
      activity = ""
    }
    do {
      let link = try await Connection.claim(code)
      try await link.check()
      try Vault.save(link)
      connection = link
      state = ProgressState(owner: link.id)
      try state.save()
      notice = nil
      observe()
    } catch { failure = error.localizedDescription }
  }
  func disconnect() {
    guard !busy else { return }
    do {
      try Vault.save(nil)
      connection = nil
      state = ProgressState(owner: UUID())
      notice = nil
      failure = nil
      observe()
      if FileManager.default.fileExists(atPath: ProgressState.file.path) {
        try FileManager.default.removeItem(at: ProgressState.file)
      }
    } catch { failure = error.localizedDescription }
  }
  func authorize(_ selected: Set<String>) async {
    guard !busy, !selected.isEmpty, connection != nil else { return }
    guard HKHealthStore.isHealthDataAvailable() else {
      failure = BridgeError.unavailable.localizedDescription
      return
    }
    busy = true
    activity = "等待健康授权"
    failure = nil
    do {
      let types = Set<HKObjectType>(Channel.all.filter { selected.contains($0.id) }.map { $0.type })
      try await health.requestAuthorization(toShare: [], read: types)
      state.selected = selected
      state.configured = true
      try state.save()
      observe()
    } catch { failure = error.localizedDescription }
    busy = false
    activity = ""
    if failure == nil { _ = await run() }
  }
  func toggleAuto(_ enabled: Bool) {
    guard !busy else { return }
    state.automatic = enabled
    do {
      try state.save()
      observe()
    } catch { failure = error.localizedDescription }
  }
  func importHistory() async {
    guard ready, !busy else { return }
    state.fullHistory = true
    do { try state.save() } catch {
      failure = error.localizedDescription
      return
    }
    _ = await run()
  }
  func pauseHistory() {
    guard !busy else { return }
    state.fullHistory = false
    do { try state.save() } catch { failure = error.localizedDescription }
  }
  func schedule() {
    BGTaskScheduler.shared.cancel(taskRequestWithIdentifier: Self.refreshID)
    guard UserDefaults.standard.bool(forKey: preference) else { return }
    let refresh = BGAppRefreshTaskRequest(identifier: Self.refreshID)
    refresh.earliestBeginDate = Date(timeIntervalSinceNow: 4 * 3600)
    do { try BGTaskScheduler.shared.submit(refresh) } catch { backgroundWarning = true }
  }
  private func observe() {
    delayed?.cancel()
    delayed = nil
    completeNotifications()
    UserDefaults.standard.set(ready && state.automatic, forKey: preference)
    for q in observers { health.stop(q) }
    observers.removeAll()
    backgroundWarning = false
    schedule()
    guard HKHealthStore.isHealthDataAvailable() else { return }
    let enabled = ready && state.automatic
    for channel in Channel.all {
      let type = channel.type
      guard enabled, state.selected.contains(channel.id) else {
        health.disableBackgroundDelivery(for: type) { _, _ in }
        continue
      }
      let q = HKObserverQuery(sampleType: type, predicate: nil) { [weak self] _, done, error in
        Task { @MainActor in
          guard let self, error == nil, self.ready, self.state.automatic else {
            done()
            return
          }
          self.queue(done)
        }
      }
      observers.append(q)
      health.execute(q)
      health.enableBackgroundDelivery(for: type, frequency: .hourly) { [weak self] ok, _ in
        if !ok { Task { @MainActor in self?.backgroundWarning = true } }
      }
    }
  }
  private func completeNotifications() {
    let callbacks = completions
    completions.removeAll()
    callbacks.forEach { $0() }
  }
  private func queue(_ done: @escaping () -> Void) {
    completions.append(done)
    guard delayed == nil else { return }
    delayed = Task {
      try? await Task.sleep(for: .seconds(2))
      guard !Task.isCancelled else { return }
      let pending = completions
      completions.removeAll()
      delayed = nil
      if let current = job { _ = await current.value }
      if !busy && ready && state.automatic { _ = await run(background: true) }
      pending.forEach { $0() }
    }
  }
  func wake() {
    restore()
    guard ready, state.automatic, !busy, UIApplication.shared.isProtectedDataAvailable else {
      return
    }
    if failure != nil || notice == "等待解锁，进度已保留"
      || Date().timeIntervalSince(state.lastSuccess ?? .distantPast) > 900
    {
      Task { _ = await run(background: true) }
    }
  }
  func cancel() { job?.cancel() }
  func run(background: Bool = false) async -> Bool {
    guard !busy, ready, let link = connection else { return false }
    guard UIApplication.shared.isProtectedDataAvailable else {
      notice = "解锁后继续同步"
      return false
    }
    busy = true
    failure = nil
    notice = nil
    activity = "检查健康数据"
    let task = Task { () -> Bool in
      do {
        try await sync(link, background: background)
        return failure == nil
      } catch {
        if Task.isCancelled {
          notice = "已暂停，进度已保存"
        } else if !UIApplication.shared.isProtectedDataAvailable
          || (error as? HKError)?.code == .errorDatabaseInaccessible
        {
          notice = "等待解锁，进度已保留"
        } else {
          failure = error.localizedDescription
        }
        state.record(notice ?? failure ?? "稍后重试")
        try? state.save()
        return false
      }
    }
    job = task
    let success = await task.value
    busy = false
    activity = ""
    job = nil
    return success
  }
  private func check() throws {
    try Task.checkCancellation()
    guard UIApplication.shared.isProtectedDataAvailable else { throw BridgeError.locked }
  }
  private func read(_ channel: Channel, history: Bool, data: Data?) async throws -> Page {
    try check()
    let anchor = try data.map { bytes -> HKQueryAnchor in
      guard let a = try NSKeyedUnarchiver.unarchivedObject(ofClass: HKQueryAnchor.self, from: bytes)
      else { throw BridgeError.storage }
      return a
    }
    // Fixed predicates for the lifetime of each anchor. Include sleep
    // crossing the cutoff in history; HealthKit UUIDs deduplicate overlaps.
    let predicate =
      history
      ? HKQuery.predicateForSamples(withStart: nil, end: state.cutoff, options: [])
      : HKQuery.predicateForSamples(withStart: state.cutoff, end: nil, options: [])
    let limit = 2500
    let query = HKAnchoredObjectQueryDescriptor<HKSample>(
      predicates: [.sample(type: channel.type, predicate: predicate)], anchor: anchor, limit: limit)
    let page = try await query.result(for: health)
    try check()
    let samples = try page.addedSamples.compactMap { try Sample($0, channel: channel) }
    let deleted = page.deletedObjects.map { Sample.key($0.uuid) }
    let next = try NSKeyedArchiver.archivedData(
      withRootObject: page.newAnchor, requiringSecureCoding: true)
    return Page(
      batch: Batch(samples: samples, deleted: deleted), anchor: next,
      more: page.addedSamples.count + deleted.count >= limit)
  }
  private func sync(_ link: Connection, background: Bool) async throws {
    try check()
    try await link.check()
    var total = 0
    var failed = [String]()
    let deadline = Date().addingTimeInterval(17)
    for history in [false, true] {
      if history && !state.fullHistory { break }
      var pending = Pending()
      var paused = false
      func flush() async throws {
        guard !pending.anchors.isEmpty else { return }
        try check()
        let next = try await pending.acknowledged(state, post: link.post)
        try check()
        try next.save()
        state = next
        total += pending.batch.count
        pending = Pending()
      }
      for (i, c) in channels.enumerated() {
        let key = (history ? "history/" : "recent/") + c.id
        var again = true
        while again {
          if history && background && Date() > deadline {
            paused = true
            break
          }
          try check()
          activity = "\(history ? "历史":"日常") · \(c.name)  \(i+1)/\(channels.count)"
          let page: Page
          do {
            page = try await read(
              c, history: history, data: pending.anchors[key] ?? state.anchors[key])
          } catch let err as HKError where err.code != .errorDatabaseInaccessible {
            failed.append(c.name)
            break
          }
          pending.add(page, key: key, history: history)
          if pending.batch.count >= 1800 || page.more { try await flush() }
          again = page.more
        }
        if paused { break }
      }
      try await flush()
      try check()
      activity = "正在更新健康概览"
      try await link.post(Batch(finish: true))
      if paused { notice = "历史同步将在下次继续" }
    }
    state.lastCount = total
    if total > 0 { state.hasReceived = true }
    if failed.isEmpty {
      state.lastSuccess = Date()
      state.record("已完成 · \(total) 项变更")
      if total == 0 && !state.hasReceived { notice = "暂未读取到手表记录，请检查健康权限。" }
    } else {
      failure = "以下指标未读取，下次重试：" + Set(failed).sorted().joined(separator: "、")
      state.record(failure!)
    }
    try state.save()
  }
}

final class Delegate: NSObject, UIApplicationDelegate {
  func application(
    _ application: UIApplication,
    didFinishLaunchingWithOptions options: [UIApplication.LaunchOptionsKey: Any]? = nil
  ) -> Bool {
    BGTaskScheduler.shared.register(forTaskWithIdentifier: Bridge.refreshID, using: .main) { task in
      Task { @MainActor in
        let bridge = Bridge.shared
        bridge.restore()
        bridge.schedule()
        guard bridge.ready, bridge.state.automatic, !bridge.busy else {
          task.setTaskCompleted(success: true)
          return
        }
        task.expirationHandler = { Task { @MainActor in bridge.cancel() } }
        let success = await bridge.run(background: true)
        task.expirationHandler = nil
        task.setTaskCompleted(success: success)
      }
    }
    Bridge.shared.restore()
    return true
  }
  func applicationProtectedDataDidBecomeAvailable(_ application: UIApplication) {
    Bridge.shared.wake()
  }
}
