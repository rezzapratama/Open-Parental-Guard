import XCTest
import PolicyCore

final class PolicyBridgeTests: XCTestCase {
    func testBlockedDomainCoversItsSubdomains() throws {
        let policy = PolicyBridge()
        try policy.load(rulesJSON: #"{"blocked_domains":["example.com"],"keywords":["judi"]}"#)
        XCTAssertTrue(policy.checkDomain("example.com").blocked)
        XCTAssertTrue(policy.checkDomain("https://sub.example.com/path").blocked)
        XCTAssertFalse(policy.checkDomain("notexample.com").blocked)
        XCTAssertEqual(policy.counts().domains, 1)
        XCTAssertEqual(policy.findKeywords("main judi"), ["judi"])
    }

    func testInvalidRulesThrowAndKeepTheOldSnapshot() throws {
        let policy = PolicyBridge()
        try policy.load(rulesJSON: #"{"keywords":["judi"]}"#)
        XCTAssertThrowsError(try policy.load(rulesJSON: #"{"time_limits":{"a":-1}}"#))
        XCTAssertEqual(policy.counts().keywords, 1)
    }

    func testBlockedPackageIsDenied() throws {
        let policy = PolicyBridge()
        try policy.load(rulesJSON: #"{"blocked_packages":["com.game"]}"#)
        let decision = policy.decideApp(
            package: "com.game",
            usedMsToday: 0,
            localMinute: 600,
            weekday: .mon,
            monotonicMs: 1
        )
        XCTAssertEqual(String(describing: decision.action), "close")
    }
}
