import HealthKit
import XCTest

@testable import OneHealthBridge

final class BridgeTests: XCTestCase {
  func testChannels() {
    XCTAssertEqual(Set(Channel.all.map(\.id)).count, 39)
    XCTAssertEqual(Channel.defaults.count, 38)
    XCTAssertTrue(
      Sample.fromWatch(product: "Watch7,2", model: nil, source: "手表", bundle: "com.apple.health"))
    XCTAssertFalse(
      Sample.fromWatch(product: "iPhone19,1", model: "iPhone", source: "iPhone", bundle: "apple"))
    XCTAssertFalse(
      Sample.fromWatch(product: "Watch7,2", model: nil, source: "COROS", bundle: "com.coros"))
  }
}

extension BridgeTests {
  func testPairCodeValidation() throws {
    let secret = String(repeating: "e", count: 64)
    let code = try PairCode("https://example.org/apple/bridge#" + secret)
    XCTAssertEqual(code.endpoint.absoluteString, "https://example.org/apple/bridge")
    XCTAssertEqual(code.nonce, secret)
    for invalid in [
      "https://example.org/apple/install", "https://x:y@example.org/apple/bridge",
      "http://example.org/apple/bridge", "https://example.org/apple/bridge?nonce=foo",
      "https://example.org/apple/bridge#bad",
    ] {
      XCTAssertThrowsError(try PairCode(invalid + "#" + secret))
    }
  }
  func testNoCheckpointOnFailure() async throws {
    let state = ProgressState(owner: UUID())
    var pending = Pending()
    let key = "history/HeartRate"
    let data = Data([1, 2])
    pending.add(
      Page(batch: Batch(deleted: ["abc"]), anchor: data, more: false), key: key, history: true)
    do {
      _ = try await pending.acknowledged(state) { _ in throw BridgeError.busy }
      XCTFail("Unexpected receipt")
    } catch {}
    XCTAssertNil(state.anchors[key])
    XCTAssertTrue(state.imported.isEmpty)
    let next = try await pending.acknowledged(state) { batch in XCTAssertEqual(batch.count, 1) }
    XCTAssertEqual(next.anchors[key], data)
    XCTAssertTrue(next.imported.contains(key))
    XCTAssertNil(next.anchors["recent/HeartRate"])
    XCTAssertEqual(
      try JSONDecoder().decode(ProgressState.self, from: JSONEncoder().encode(next)).anchors[key],
      data)
  }
  func testSampleUnits() throws {
    let device = HKDevice(
      name: "Test", manufacturer: "Apple", model: "Watch", hardwareVersion: nil,
      firmwareVersion: nil, softwareVersion: nil, localIdentifier: nil, udiDeviceIdentifier: nil)
    for channel in Channel.all {
      guard let type = channel.type as? HKQuantityType, let unit = channel.unit else { continue }
      XCTAssertTrue(type.is(compatibleWith: unit), channel.id)
      let t = Date()
      let item = HKQuantitySample(
        type: type, quantity: HKQuantity(unit: unit, doubleValue: 0.99), start: t,
        end: t.addingTimeInterval(1), device: device, metadata: nil)
      let row = try XCTUnwrap(Sample(item, channel: channel))
      XCTAssertEqual(row.kind, channel.id)
      XCTAssertEqual(
        row.value, ["OxygenSaturation", "BodyFatPercentage"].contains(row.kind) ? 99 : 0.99,
        accuracy: 0.001)
      XCTAssertEqual(row.id.count, 32)
    }
  }
}
