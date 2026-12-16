import Foundation

/// Pembungkus tipis `PolicyEngine`. Satu instance memegang snapshot aturan.
/// Keputusan berasal dari inti Rust yang sama dengan Android dan dashboard.
public final class PolicyBridge {
    private let engine = PolicyEngine()

    public init() {}

    /// Payload tidak valid melempar `PolicyException` dan snapshot lama tetap.
    public func load(rulesJSON: String) throws {
        try engine.replaceRulesJson(json: rulesJSON)
    }

    public func counts() -> (packages: Int, domains: Int, keywords: Int) {
        let rules = engine.rules()
        return (rules.blockedPackages.count, rules.blockedDomains.count, rules.keywords.count)
    }

    public func checkDomain(_ text: String) -> DomainDecision {
        engine.checkDomain(text: text)
    }

    public func findKeywords(_ text: String) -> [String] {
        engine.findKeywords(text: text)
    }

    public func decideApp(
        package: String,
        usedMsToday: UInt64,
        localMinute: UInt32,
        weekday: Weekday,
        monotonicMs: UInt64
    ) -> AppDecision {
        engine.decideApp(
            package: package,
            usedMsToday: usedMsToday,
            localMinute: localMinute,
            weekday: weekday,
            monotonicMs: monotonicMs
        )
    }
}
