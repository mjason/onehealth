import HealthKit

struct Channel: Identifiable {
  let type: HKSampleType
  let name: String
  let unit: HKUnit?
  var id: String {
    type.identifier.replacingOccurrences(of: "HKQuantityTypeIdentifier", with: "")
      .replacingOccurrences(of: "HKCategoryTypeIdentifier", with: "")
  }
  init(_ key: HKQuantityTypeIdentifier, _ title: String, _ u: String) {
    type = HKQuantityType(key)
    name = title
    unit =
      key == .vo2Max
      ? HKUnit.literUnit(with: .milli).unitDivided(
        by: .gramUnit(with: .kilo).unitMultiplied(by: .minute())) : HKUnit(from: u)
  }
  init(_ type: HKSampleType, _ name: String) {
    self.type = type
    self.name = name
    unit = nil
  }
  static let all: [Channel] = [
    Channel(HKCategoryType(.sleepAnalysis), "睡眠分期"),
    Channel(.stepCount, "步数", "count"),
    Channel(.activeEnergyBurned, "活动能量", "kcal"),
    Channel(.basalEnergyBurned, "静息能量", "kcal"),
    Channel(.appleExerciseTime, "锻炼", "min"),
    Channel(.appleStandTime, "站立", "min"),
    Channel(.flightsClimbed, "爬楼", "count"),
    Channel(.distanceWalkingRunning, "步行与跑步", "km"),
    Channel(.distanceCycling, "骑行距离", "km"),
    Channel(.distanceSwimming, "游泳距离", "m"),
    Channel(.restingHeartRate, "静息心率", "count/min"),
    Channel(.heartRate, "平均心率", "count/min"),
    Channel(.walkingHeartRateAverage, "步行心率", "count/min"),
    Channel(.heartRateVariabilitySDNN, "HRV", "ms"),
    Channel(.oxygenSaturation, "血氧", "%"),
    Channel(.respiratoryRate, "呼吸频率", "count/min"),
    Channel(.vo2Max, "最大摄氧量", "ml/kg*min"),
    Channel(.heartRateRecoveryOneMinute, "心率恢复", "count/min"),
    Channel(.appleSleepingWristTemperature, "睡眠腕温", "degC"),
    Channel(.bodyTemperature, "体温", "degC"),
    Channel(.bodyMass, "体重", "kg"),
    Channel(.bodyFatPercentage, "体脂率", "%"),
    Channel(.bodyMassIndex, "BMI", "count"),
    Channel(.leanBodyMass, "瘦体重", "kg"),
    Channel(.height, "身高", "cm"),
    Channel(.bloodPressureSystolic, "收缩压", "mmHg"),
    Channel(.bloodPressureDiastolic, "舒张压", "mmHg"),
    Channel(.bloodGlucose, "血糖", "mg/dL"),
    Channel(.runningPower, "跑步功率", "W"),
    Channel(.runningSpeed, "跑步速度", "m/s"),
    Channel(.runningStrideLength, "跑步步长", "m"),
    Channel(.runningGroundContactTime, "触地时间", "ms"),
    Channel(.runningVerticalOscillation, "垂直振幅", "cm"),
    Channel(.cyclingPower, "骑行功率", "W"),
    Channel(.cyclingCadence, "骑行踏频", "count/min"),
    Channel(.walkingSpeed, "步行速度", "m/s"),
    Channel(.dietaryWater, "饮水", "ml"),
    Channel(.dietaryEnergyConsumed, "摄入能量", "kcal"),
    Channel(HKObjectType.workoutType(), "手表训练摘要"),
  ]
  static var defaults: Set<String> {
    Set(all.filter { $0.unit != nil || $0.id == "SleepAnalysis" }.map(\.id))
  }
}

struct Session: Codable {
  let sport: String
  let km, bpm, kcal: Double?
}
struct Sample: Codable {
  let id, kind: String
  let start, end: Int64
  let value: Double
  let workout: Session?
  static func key(_ uuid: UUID) -> String {
    uuid.uuidString.lowercased().replacingOccurrences(of: "-", with: "")
  }
  static func fromWatch(product: String?, model: String?, source: String, bundle: String) -> Bool {
    guard !bundle.lowercased().contains("coros") else { return false }
    return product?.lowercased().hasPrefix("watch") == true
      || model?.lowercased().contains("watch") == true
      || source.lowercased().replacingOccurrences(of: " ", with: "").contains("applewatch")
  }
  init?(_ sample: HKSample, channel: Channel) throws {
    let rev = sample.sourceRevision
    guard
      Self.fromWatch(
        product: rev.productType, model: sample.device?.model, source: rev.source.name,
        bundle: rev.source.bundleIdentifier)
    else { return nil }
    id = Self.key(sample.uuid)
    start = Int64((sample.startDate.timeIntervalSince1970 * 1000).rounded())
    end = Int64((sample.endDate.timeIntervalSince1970 * 1000).rounded())
    if let q = sample as? HKQuantitySample, let u = channel.unit {
      guard q.quantity.is(compatibleWith: u) else { throw BridgeError.unit }
      kind = channel.id
      let n = q.quantity.doubleValue(for: u)
      value = channel.id == "OxygenSaturation" || channel.id == "BodyFatPercentage" ? n * 100 : n
      workout = nil
    } else if let c = sample as? HKCategorySample, (1...5).contains(c.value), end > start {
      kind = "SleepAnalysis"
      value = Double(c.value)
      workout = nil
    } else if let w = sample as? HKWorkout, w.duration > 0 {
      kind = "Workout"
      value = w.duration / 60
      let sports: [HKWorkoutActivityType: String] = [
        .running: "跑步", .walking: "步行", .cycling: "骑行", .swimming: "游泳", .hiking: "徒步",
        .traditionalStrengthTraining: "力量", .functionalStrengthTraining: "功能训练", .yoga: "瑜伽",
        .rowing: "划船", .highIntensityIntervalTraining: "间歇训练", .elliptical: "椭圆机",
        .badminton: "羽毛球", .tennis: "网球", .basketball: "篮球",
      ]
      workout = Session(
        sport: sports[w.workoutActivityType] ?? "其他",
        km: w.totalDistance.map { $0.doubleValue(for: .meter()) / 1000 },
        bpm: w.statistics(for: HKQuantityType(.heartRate))?.averageQuantity()?.doubleValue(
          for: HKUnit(from: "count/min")),
        kcal: w.statistics(for: HKQuantityType(.activeEnergyBurned))?.sumQuantity()?.doubleValue(
          for: .kilocalorie()))
    } else {
      return nil
    }
  }
}
struct Batch: Codable {
  var finish = false
  var samples: [Sample] = []
  var deleted: [String] = []
  var count: Int { samples.count + deleted.count }
}
