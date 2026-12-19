import Foundation
import Security

enum BridgeError: LocalizedError {
  case invalid, expired, denied
  case server(Int)
  case receipt, locked, unavailable, storage, unit, busy
  var errorDescription: String? {
    switch self {
    case .invalid: return "请使用数据中心的 Bridge 配对码，检查是否为 HTTPS 或本地网络地址。"
    case .expired: return "配对码已失效，请在数据中心重新生成。"
    case .denied: return "设备访问已失效，请重新配对。"
    case .server(let code): return "服务器返回 \(code)，请检查服务版本和上传地址。"
    case .receipt: return "未收到服务器确认，进度已保留。"
    case .locked: return "设备已锁定，解锁后再试。"
    case .unavailable: return "此设备无法使用 Apple 健康。"
    case .storage: return "无法保存设备配置，请检查储存空间。"
    case .unit: return "健康样本单位不匹配。"
    case .busy: return "服务器正在处理其他数据，下次同步将重试。"
    }
  }
}

struct PairCode: Identifiable {
  let endpoint: URL
  let nonce: String
  var id: URL { endpoint }
  init(_ text: String) throws {
    guard var parts = URLComponents(string: text.trimmingCharacters(in: .whitespacesAndNewlines)),
      let host = parts.host, !host.isEmpty, parts.user == nil, parts.password == nil,
      parts.query == nil,
      parts.percentEncodedPath.hasSuffix("/apple/bridge"),
      let code = parts.fragment, code.utf8.count == 64, code.allSatisfy({ $0.isHexDigit }),
      parts.scheme == "https" || (parts.scheme == "http" && Self.local(host))
    else { throw BridgeError.invalid }
    parts.fragment = nil
    guard let url = parts.url, url.standardized == url else { throw BridgeError.invalid }
    endpoint = url
    nonce = code
  }
  private static func local(_ host: String) -> Bool {
    if host == "localhost" || host.hasSuffix(".local") { return true }
    let octets = host.split(separator: ".", omittingEmptySubsequences: false)
    guard octets.count == 4, octets.allSatisfy({ UInt8($0).map { String($0) } == String($0) }),
      let a = Int(octets[0]), let b = Int(octets[1])
    else { return false }
    return a == 10 || a == 127 || (a == 172 && (16...31).contains(b)) || (a == 192 && b == 168)
      || (a == 100 && (64...127).contains(b))
  }
}
private final class NoRedirect: NSObject, URLSessionTaskDelegate {
  func urlSession(
    _ session: URLSession, task: URLSessionTask,
    willPerformHTTPRedirection response: HTTPURLResponse, newRequest request: URLRequest,
    completionHandler: @escaping (URLRequest?) -> Void
  ) { completionHandler(nil) }
}

struct Connection: Codable {
  let endpoint: URL
  let token: String
  let id: UUID
  private static let session: URLSession = {
    let config = URLSessionConfiguration.ephemeral
    config.timeoutIntervalForRequest = 45
    config.timeoutIntervalForResource = 90
    config.httpShouldSetCookies = false
    config.urlCache = nil
    return URLSession(configuration: config, delegate: NoRedirect(), delegateQueue: nil)
  }()
  private static func send(_ url: URL, body: Data? = nil, token: String? = nil) async throws -> Data
  {
    var request = URLRequest(url: url)
    if let body {
      request.httpMethod = "POST"
      request.httpBody = body
      request.setValue("application/json", forHTTPHeaderField: "Content-Type")
    }
    if let token { request.setValue("Bearer " + token, forHTTPHeaderField: "Authorization") }
    let (data, response) = try await session.data(for: request)
    guard let http = response as? HTTPURLResponse else { throw BridgeError.receipt }
    switch http.statusCode {
    case 200: return data
    case 401, 403: throw BridgeError.denied
    case 409: throw BridgeError.busy
    case 410: throw BridgeError.expired
    default: throw BridgeError.server(http.statusCode)
    }
  }
  static func claim(_ code: PairCode) async throws -> Connection {
    let claim = code.endpoint.deletingLastPathComponent().appendingPathComponent("bridge-pair")
    let data = try await send(claim, body: JSONEncoder().encode(["nonce": code.nonce]))
    guard let token = try JSONDecoder().decode([String: String].self, from: data)["token"],
      token.count == 64, token.allSatisfy({ $0.isHexDigit })
    else { throw BridgeError.receipt }
    return Connection(endpoint: code.endpoint, token: token, id: UUID())
  }
  func check() async throws {
    let data = try await Self.send(endpoint, token: token)
    guard data == Data("OH_BRIDGE_1".utf8) else { throw BridgeError.receipt }
  }
  func post(_ batch: Batch) async throws {
    let data = try await Self.send(endpoint, body: JSONEncoder().encode(batch), token: token)
    guard data == Data("OH_OK".utf8) else { throw BridgeError.receipt }
  }
}

enum Vault {
  private static let query: [String: Any] = [
    kSecClass as String: kSecClassGenericPassword,
    kSecAttrService as String: "local.onehealth.personal.bridge",
    kSecAttrAccount as String: "pairing",
  ]
  static func read() throws -> Connection? {
    var q = query
    q[kSecReturnData as String] = true
    var item: CFTypeRef?
    let result = SecItemCopyMatching(q as CFDictionary, &item)
    if result == errSecItemNotFound { return nil }
    guard result == errSecSuccess, let data = item as? Data else { throw BridgeError.storage }
    return try JSONDecoder().decode(Connection.self, from: data)
  }
  static func save(_ link: Connection?) throws {
    guard let link else {
      let r = SecItemDelete(query as CFDictionary)
      guard r == errSecSuccess || r == errSecItemNotFound else { throw BridgeError.storage }
      return
    }
    let attributes: [String: Any] = [
      kSecValueData as String: try JSONEncoder().encode(link),
      kSecAttrAccessible as String: kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
    ]
    let result = SecItemUpdate(query as CFDictionary, attributes as CFDictionary)
    if result == errSecItemNotFound {
      guard
        SecItemAdd(query.merging(attributes) { a, _ in a } as CFDictionary, nil) == errSecSuccess
      else { throw BridgeError.storage }
    } else if result != errSecSuccess {
      throw BridgeError.storage
    }
  }
}
