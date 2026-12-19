import XCTest
@testable import PagariKit

final class PairingProtocolTests: XCTestCase {
    func testRequestBodyUsesTheDashboardFieldNames() throws {
        let data = try PairingRequest(code: "123456", deviceName: "iPhone").body()
        let obj = try XCTUnwrap(JSONSerialization.jsonObject(with: data) as? [String: String])
        XCTAssertEqual(obj["code"], "123456")
        XCTAssertEqual(obj["device_name"], "iPhone")
    }

    func testPairedResponseNeedsStatusCodeAndToken() {
        let data = Data(#"{"status":"paired","token":"tok","release_code":"rel"}"#.utf8)
        let response = PairingResponse.parse(data)
        XCTAssertTrue(response.success)
        XCTAssertEqual(response.token, "tok")
        XCTAssertEqual(response.releaseCode, "rel")
    }

    func testPairedStatusWithoutTokenIsNotSuccess() {
        let response = PairingResponse.parse(Data(#"{"status":"paired"}"#.utf8))
        XCTAssertFalse(response.success)
    }

    func testInvalidCodeIsNotSuccess() {
        let response = PairingResponse.parse(Data(#"{"status":"invalid_code"}"#.utf8))
        XCTAssertFalse(response.success)
        XCTAssertEqual(response.status, "invalid_code")
    }

    func testMalformedBodyIsAFailedPairing() {
        let response = PairingResponse.parse(Data("bukan json".utf8))
        XCTAssertEqual(response, PairingResponse(status: "error"))
    }

    func testUnknownFieldsAreIgnored() {
        let data = Data(#"{"status":"paired","token":"tok","future":1}"#.utf8)
        XCTAssertEqual(PairingResponse.parse(data).token, "tok")
    }
}

final class RulesSummaryTests: XCTestCase {
    func testCountsEveryListAndCapability() {
        let json = """
        {
          "blocked_packages": ["a", "b"],
          "blocked_domains": ["x.test", "y.test", "z.test"],
          "keywords": ["kata"],
          "time_limits": {"a": 60, "b": 30},
          "downtime": [{"start": 1}],
          "zones": [{"name": "rumah"}],
          "capabilities": {"location": true, "comms": false, "web": true}
        }
        """
        let summary = RulesSummary.parse(Data(json.utf8))
        XCTAssertEqual(
            summary,
            RulesSummary(
                blockedPackages: 2,
                blockedDomains: 3,
                keywords: 1,
                timeLimits: 2,
                downtimeWindows: 1,
                zones: 1,
                capabilitiesOn: ["location", "web"]
            )
        )
    }

    func testMissingFieldsCountAsZero() {
        let summary = RulesSummary.parse(Data("{}".utf8))
        XCTAssertEqual(summary?.blockedPackages, 0)
        XCTAssertEqual(summary?.capabilitiesOn, [])
    }

    func testNonObjectBodyIsRejected() {
        XCTAssertNil(RulesSummary.parse(Data("[]".utf8)))
        XCTAssertNil(RulesSummary.parse(Data("bukan json".utf8)))
    }
}
