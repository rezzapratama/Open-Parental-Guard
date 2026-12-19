import Foundation

/// Body of `POST /pair`. Mirrors the Android agent's two fields.
public struct PairingRequest: Encodable, Equatable {
    public let code: String
    public let deviceName: String

    enum CodingKeys: String, CodingKey {
        case code
        case deviceName = "device_name"
    }

    public init(code: String, deviceName: String) {
        self.code = code
        self.deviceName = deviceName
    }

    public func body() throws -> Data {
        try JSONEncoder().encode(self)
    }
}

/// Answer to `POST /pair`. Unknown fields are ignored.
public struct PairingResponse: Decodable, Equatable {
    public let status: String
    public let token: String?
    public let releaseCode: String?
    public let remoteHost: String?
    public let remoteAuthKey: String?

    enum CodingKeys: String, CodingKey {
        case status
        case token
        case releaseCode = "release_code"
        case remoteHost = "remote_host"
        case remoteAuthKey = "remote_authkey"
    }

    public init(
        status: String,
        token: String? = nil,
        releaseCode: String? = nil,
        remoteHost: String? = nil,
        remoteAuthKey: String? = nil
    ) {
        self.status = status
        self.token = token
        self.releaseCode = releaseCode
        self.remoteHost = remoteHost
        self.remoteAuthKey = remoteAuthKey
    }

    public var success: Bool {
        status == "paired" && !(token ?? "").isEmpty
    }

    /// Never throws: a malformed answer becomes a failed pairing.
    public static func parse(_ data: Data) -> PairingResponse {
        (try? JSONDecoder().decode(PairingResponse.self, from: data))
            ?? PairingResponse(status: "error")
    }
}
