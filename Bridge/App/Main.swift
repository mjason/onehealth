import AVFoundation
import SwiftUI
import VisionKit

@main struct OneHealthApp: App {
  @UIApplicationDelegateAdaptor(Delegate.self) var delegate
  @Environment(\.scenePhase) var phase
  var body: some Scene {
    WindowGroup {
      Dashboard().environmentObject(Bridge.shared)
        .onChange(of: phase, initial: true) { _, next in if next == .active { Bridge.shared.wake() }
        }
    }
  }
}

private struct Scanner: UIViewControllerRepresentable {
  var scan: (String) -> Void
  var failed: () -> Void
  func makeCoordinator() -> Coordinator { Coordinator(self) }
  func makeUIViewController(context: Context) -> DataScannerViewController {
    let camera = DataScannerViewController(
      recognizedDataTypes: [.barcode(symbologies: [.qr])], qualityLevel: .balanced,
      recognizesMultipleItems: false, isHighlightingEnabled: true)
    camera.delegate = context.coordinator
    do { try camera.startScanning() } catch { Task { @MainActor in failed() } }
    return camera
  }
  func updateUIViewController(_ camera: DataScannerViewController, context: Context) {}
  static func dismantleUIViewController(
    _ camera: DataScannerViewController, coordinator: Coordinator
  ) { camera.stopScanning() }
  final class Coordinator: NSObject, DataScannerViewControllerDelegate {
    let host: Scanner
    var completed = false
    init(_ host: Scanner) { self.host = host }
    func dataScanner(
      _ scanner: DataScannerViewController, didAdd items: [RecognizedItem],
      allItems: [RecognizedItem]
    ) {
      guard !completed, case .barcode(let code) = items.first, let text = code.payloadStringValue
      else { return }
      completed = true
      scanner.stopScanning()
      host.scan(text)
    }
    func dataScanner(
      _ scanner: DataScannerViewController,
      becameUnavailableWithError error: DataScannerViewController.ScanningUnavailable
    ) { host.failed() }
  }
}

private let teal = Color(red: 0.02, green: 0.47, blue: 0.40)
private let lime = Color(red: 0.85, green: 1, blue: 0.71)
private struct Mark: View {
  var body: some View {
    ZStack {
      RoundedRectangle(cornerRadius: 11, style: .continuous).fill(teal.gradient)
      HStack(spacing: 2) {
        ForEach(0..<4) { i in
          Capsule().fill(lime).frame(width: 3.6, height: i == 1 || i == 2 ? 19 : 10)
        }
      }
      .rotationEffect(.degrees(18))
    }.frame(width: 38, height: 38)
  }
}
private struct LinkArtwork: View {
  var body: some View {
    GeometryReader { geo in
      let w = geo.size.width
      let h = geo.size.height
      ZStack {
        Canvas { ctx, _ in
          for i in 0..<6 {
            let width = w * (0.54 + Double(i) * 0.085)
            let height = h * (0.44 + Double(i) * 0.10)
            ctx.stroke(
              Path(
                ellipseIn: CGRect(
                  x: (w - width) / 2, y: (h - height) / 2, width: width, height: height)),
              with: .color(teal.opacity(0.25 - Double(i) * 0.038)), lineWidth: 1)
          }
          var path = Path()
          path.move(to: CGPoint(x: w * 0.29, y: h / 2))
          path.addLine(to: CGPoint(x: w * 0.71, y: h / 2))
          ctx.stroke(
            path, with: .color(teal.opacity(0.64)),
            style: StrokeStyle(lineWidth: 2, lineCap: .round, dash: [1, 5]))
        }
        HStack(spacing: 0) {
          ForEach(["applewatch", "arrow.left.arrow.right", "server.rack"], id: \.self) { symbol in
            let center = symbol == "arrow.left.arrow.right"
            Image(systemName: symbol).font(.system(size: center ? 16 : 30, weight: .medium))
              .foregroundStyle(center ? lime : teal)
              .frame(width: center ? 38 : 66, height: center ? 38 : 66)
              .background(
                center ? teal : Color(uiColor: .secondarySystemGroupedBackground), in: Circle()
              )
              .shadow(color: teal.opacity(0.11), radius: 9, y: 5)
              .frame(width: w * 0.245)
          }
        }
      }
    }.frame(height: 184).accessibilityHidden(true)
  }
}

private struct Dashboard: View {
  @EnvironmentObject var bridge: Bridge
  @State private var camera = false
  @State private var code: PairCode?
  @State private var permissions = false
  @State private var disconnect = false
  @State private var history = false
  @State private var paste = false
  @State private var raw = ""
  @State private var showLog = false
  @Environment(\.colorScheme) var theme
  var body: some View {
    NavigationStack {
      ScrollView {
        VStack(alignment: .leading, spacing: 20) {
          HStack(spacing: 10) {
            Mark()
            VStack(alignment: .leading, spacing: 1) {
              Text("OneHealth").font(.system(.title3, design: .rounded, weight: .bold))
              Text("Bridge").font(.subheadline).foregroundStyle(.secondary)
            }
            Spacer()
            if bridge.connection != nil {
              Menu {
                Button("查看同步记录", systemImage: "clock.arrow.circlepath") { showLog = true }
                Button("断开连接", systemImage: "link.badge.minus", role: .destructive) {
                  disconnect = true
                }
              } label: {
                Image(systemName: "ellipsis").frame(width: 40, height: 40).background(
                  .thinMaterial, in: Circle())
              }.disabled(bridge.busy).accessibilityLabel("设备设置")
            }
          }
          if let link = bridge.connection { overview(link) } else { onboarding }
          if let message = bridge.failure ?? bridge.notice {
            Label(
              message, systemImage: bridge.failure == nil ? "info.circle" : "exclamationmark.circle"
            )
            .font(.callout).foregroundStyle(bridge.failure == nil ? .secondary : Color.orange)
          }
        }.padding(.horizontal, 21).padding(.vertical, 18).frame(maxWidth: 550)
      }
      .background {
        ZStack {
          Color(uiColor: .systemGroupedBackground)
          LinearGradient(
            colors: [teal.opacity(0.12), .clear], startPoint: .topLeading, endPoint: .center)
        }.ignoresSafeArea()
      }
      .toolbar(.hidden, for: .navigationBar)
      .sheet(isPresented: $permissions) { Permissions().environmentObject(bridge) }
      .sheet(isPresented: $showLog) {
        NavigationStack {
          List {
            ForEach(Array(bridge.state.log.enumerated()), id: \.offset) { _, line in
              Text(line).font(.callout)
            }
          }.overlay { if bridge.state.log.isEmpty { Text("暂无同步记录").foregroundStyle(.secondary) } }
            .navigationTitle("同步记录").toolbar { Button("完成") { showLog = false } }
        }
      }
      .sheet(isPresented: $camera) {
        NavigationStack {
          Scanner(
            scan: { v in
              camera = false
              parse(v)
            },
            failed: {
              camera = false
              bridge.failure = "无法打开相机，请改用配对链接。"
            }
          )
          .navigationTitle("扫描 Bridge 配对码").navigationBarTitleDisplayMode(.inline).toolbar {
            Button("取消") { camera = false }
          }
        }
      }
      .alert("粘贴配对链接", isPresented: $paste) {
        TextField("配对链接", text: $raw).autocorrectionDisabled().textInputAutocapitalization(.never)
        Button("取消", role: .cancel) { raw = "" }
        Button("继续") {
          parse(raw)
          raw = ""
        }
      } message: {
        Text("在数据中心选择「配对 Bridge」，复制二维码下方的链接。")
      }
      .alert(
        "确认服务器", isPresented: Binding(get: { code != nil }, set: { if !$0 { code = nil } }),
        presenting: code
      ) { item in
        Button("取消", role: .cancel) {}
        Button("连接") {
          Task {
            await bridge.pair(item)
            if bridge.connection != nil { permissions = true }
          }
        }
      } message: { item in
        Text(
          item.endpoint.absoluteString + "\n"
            + (item.endpoint.scheme == "http" ? "此地址使用明文 HTTP，仅在可信加密网络使用。" : "请确认这是你信任的服务器。")
            + "授权后，所选健康数据会发送至此地址。")
      }
      .alert("断开这台 iPhone？", isPresented: $disconnect) {
        Button("取消", role: .cancel) {}
        Button("断开", role: .destructive) { bridge.disconnect() }
      } message: {
        Text("将移除本机凭证和同步进度。服务器数据保留，如需撤销令牌，请在数据中心操作。")
      }
      .alert("补传全部历史？", isPresented: $history) {
        Button("取消", role: .cancel) {}
        Button("开始补传") { Task { await bridge.importHistory() } }
      } message: {
        Text("将分批上传所选项目的早期手表记录。首次建议接入电源并保持解锁，可随时暂停。")
      }
    }.tint(theme == .dark ? .mint : teal)
  }
  private func parse(_ text: String) {
    do { code = try PairCode(text) } catch { bridge.failure = error.localizedDescription }
  }
  private func startCamera() {
    Task {
      guard DataScannerViewController.isSupported, await AVCaptureDevice.requestAccess(for: .video),
        DataScannerViewController.isAvailable
      else {
        bridge.failure = "相机不可用，请开启相机权限，或粘贴配对链接。"
        return
      }
      camera = true
    }
  }
  private func primary(_ name: String, _ icon: String, action: @escaping () -> Void) -> some View {
    Button(action: action) {
      Label(name, systemImage: icon).font(.headline).foregroundStyle(.white).frame(
        maxWidth: .infinity, minHeight: 54
      ).background(teal, in: Capsule())
    }.buttonStyle(.plain)
  }
  private var onboarding: some View {
    VStack(spacing: 0) {
      LinkArtwork()
      Text("连接你的资料库").font(.system(.title, design: .rounded, weight: .bold)).padding(.top, 16)
      Text("将 Apple Watch 的健康记录\n同步到自己的 OneHealth 服务器。")
        .multilineTextAlignment(.center).lineSpacing(4).foregroundStyle(.secondary).padding(
          .top, 12)
      VStack(alignment: .leading, spacing: 16) {
        Label("在网页端打开「数据中心」", systemImage: "rectangle.on.rectangle")
        Label("选择「配对 Bridge」生成二维码", systemImage: "qrcode")
        Label("扫码后选择要同步的健康项目", systemImage: "checklist")
      }.labelStyle(.titleAndIcon).font(.subheadline).frame(maxWidth: .infinity, alignment: .leading)
        .padding(20)
        .background(
          Color(uiColor: .secondarySystemGroupedBackground), in: RoundedRectangle(cornerRadius: 22)
        ).padding(.vertical, 27)
      primary(bridge.busy ? bridge.activity : "扫描配对码", "qrcode.viewfinder", action: startCamera)
        .disabled(bridge.busy)
      Button("粘贴配对链接") { paste = true }.padding(.top, 18).disabled(bridge.busy)
      Label("只读访问，不会更改 Apple 健康", systemImage: "lock").font(.footnote).foregroundStyle(.secondary)
        .padding(.top, 30)
    }.frame(maxWidth: .infinity)
  }
  @ViewBuilder private func overview(_ link: Connection) -> some View {
    VStack(alignment: .leading, spacing: 16) {
      HStack {
        Label(link.endpoint.host() ?? "服务器", systemImage: "server.rack").lineLimit(1)
        Spacer()
        Image(systemName: bridge.failure != nil ? "exclamationmark.circle" : "link")
          .foregroundStyle(lime)
      }.font(.subheadline)
      Text(
        bridge.busy
          ? bridge.activity
          : !bridge.ready
            ? "选择同步项目"
            : bridge.failure != nil
              ? "等待重试"
              : bridge.notice != nil ? "同步提示" : bridge.state.lastSuccess == nil ? "等待首次同步" : "同步完成"
      ).font(.title2.bold())
      if bridge.busy { ProgressView().tint(.white) }
      if let last = bridge.state.lastSuccess {
        Text("最近成功　" + last.formatted(date: .abbreviated, time: .shortened)).font(.subheadline)
        Text("上次上传 \(bridge.state.lastCount) 项变更").font(.footnote)
      } else {
        Text("首次读取近 7 天的记录，之后只传变化。").font(.subheadline)
      }
    }.foregroundStyle(.white).padding(22).frame(maxWidth: .infinity, alignment: .leading)
      .background(
        LinearGradient(
          colors: [teal, Color(red: 0, green: 0.28, blue: 0.26)], startPoint: .topLeading,
          endPoint: .bottomTrailing), in: RoundedRectangle(cornerRadius: 26))
    if bridge.busy {
      Button("停止本次同步") { bridge.cancel() }.frame(maxWidth: .infinity)
    } else if !bridge.ready {
      primary("选择项目并授权", "checklist") { permissions = true }
    } else {
      primary("立即同步", "arrow.triangle.2.circlepath") { Task { _ = await bridge.run() } }
      VStack(spacing: 17) {
        Toggle(isOn: Binding(get: { bridge.state.automatic }, set: bridge.toggleAuto)) {
          Label("自动同步", systemImage: "arrow.clockwise.icloud")
        }
        Divider()
        Button {
          permissions = true
        } label: {
          HStack {
            Label("健康项目", systemImage: "slider.horizontal.3")
            Spacer()
            Text("已选 \(bridge.channels.count) 项").foregroundStyle(.secondary)
            Image(systemName: "chevron.right").font(.caption)
          }
        }
        Divider()
        Button {
          showLog = true
        } label: {
          HStack {
            Label("同步记录", systemImage: "clock.arrow.circlepath")
            Spacer()
            Image(systemName: "chevron.right").font(.caption)
          }
        }
      }.padding(19).background(
        Color(uiColor: .secondarySystemGroupedBackground), in: RoundedRectangle(cornerRadius: 22))
      Text(
        bridge.backgroundWarning
          ? "部分后台任务不可用，请检查后台 App 刷新设置。" : "自动同步由 iOS 调度。锁屏期间无法读取时保留进度，下次唤醒或打开 App 后继续。"
      ).font(.footnote).foregroundStyle(.secondary)
      VStack(alignment: .leading, spacing: 10) {
        Label("历史记录", systemImage: "archivebox").font(.headline)
        Text(
          bridge.state.fullHistory
            ? "已完成首次回填 \(bridge.completeCount) / \(bridge.channels.count) 个项目"
            : "可按项目补齐 7 天以前的手表记录，进度保存在本机。"
        ).font(.subheadline).foregroundStyle(.secondary)
        if bridge.state.fullHistory {
          ProgressView(
            value: Double(bridge.completeCount), total: Double(max(bridge.channels.count, 1)))
          Button("暂停历史同步") { bridge.pauseHistory() }
        } else {
          Button(bridge.completeCount > 0 ? "继续历史同步" : "补传全部历史") { history = true }
        }
      }.padding(19).frame(maxWidth: .infinity, alignment: .leading).background(
        Color(uiColor: .secondarySystemGroupedBackground), in: RoundedRectangle(cornerRadius: 22))
    }
  }
}
private struct Permissions: View {
  @EnvironmentObject var bridge: Bridge
  @Environment(\.dismiss) var dismiss
  @State private var selected = Set<String>()
  var body: some View {
    NavigationStack {
      List {
        Section {
          Button(selected.count == Channel.all.count ? "取消全选" : "全选") {
            selected = selected.count == Channel.all.count ? [] : Set(Channel.all.map(\.id))
          }
          ForEach(Channel.all) { c in
            Toggle(
              c.name,
              isOn: Binding(
                get: { selected.contains(c.id) },
                set: { on in if on { selected.insert(c.id) } else { selected.remove(c.id) } }))
          }
        } header: {
          Text("选择上传范围 · \(selected.count) 项")
        } footer: {
          Text(
            "仅同步 Apple Watch 来源。使用高驰训练时可保持手表训练摘要关闭。更改读取权限请前往「健康」的个人资料 → App 与服务 → OneHealth。关闭项目不会删除服务器已有记录。"
          )
        }
      }.navigationTitle("健康项目").navigationBarTitleDisplayMode(.inline)
        .toolbar { ToolbarItem(placement: .cancellationAction) { Button("取消") { dismiss() } } }
        .safeAreaInset(edge: .bottom) {
          Button("授权并同步") {
            let items = selected
            dismiss()
            Task { await bridge.authorize(items) }
          }
          .buttonStyle(.borderedProminent).controlSize(.large).disabled(selected.isEmpty).frame(
            maxWidth: .infinity
          ).padding().background(.bar)
        }
        .onAppear { selected = bridge.state.selected }
    }
  }
}
