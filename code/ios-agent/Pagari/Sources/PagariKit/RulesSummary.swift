import Foundation

/// Ringkasan aturan dari `GET /rules`. B1 hanya menampilkan isi, bukan menerapkan.
public struct RulesSummary: Equatable {
    public let blockedPackages: Int
    public let blockedDomains: Int
    public let keywords: Int
    public let timeLimits: Int
    public let downtimeWindows: Int
    public let zones: Int
    public let capabilitiesOn: [String]

    public init(
        blockedPackages: Int,
        blockedDomains: Int,
        keywords: Int,
        timeLimits: Int,
        downtimeWindows: Int,
        zones: Int,
        capabilitiesOn: [String]
    ) {
        self.blockedPackages = blockedPackages
        self.blockedDomains = blockedDomains
        self.keywords = keywords
        self.timeLimits = timeLimits
        self.downtimeWindows = downtimeWindows
        self.zones = zones
        self.capabilitiesOn = capabilitiesOn
    }

    /// Null bila body bukan objek JSON. Field yang hilang dihitung nol.
    public static func parse(_ data: Data) -> RulesSummary? {
        guard let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any] else {
            return nil
        }
        func count(_ key: String) -> Int {
            if let array = obj[key] as? [Any] { return array.count }
            if let dict = obj[key] as? [String: Any] { return dict.count }
            return 0
        }
        var capabilities: [String] = []
        if let caps = obj["capabilities"] as? [String: Any] {
            capabilities = caps
                .filter { ($0.value as? Bool) == true }
                .map(\.key)
                .sorted()
        }
        return RulesSummary(
            blockedPackages: count("blocked_packages"),
            blockedDomains: count("blocked_domains"),
            keywords: count("keywords"),
            timeLimits: count("time_limits"),
            downtimeWindows: count("downtime"),
            zones: count("zones"),
            capabilitiesOn: capabilities
        )
    }
}
