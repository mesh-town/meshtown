import Foundation

/// Text for the result code of `meshtown_start`. Shared by the app and the tunnel extension.
enum StartCode {
    static func describe(_ code: Int32) -> String {
        switch code {
        case 0: return "started"
        case -1: return "the node is already running (-1)"
        case -2: return "bad settings path (-2)"
        case -3: return "the node did not start; see node.log (-3)"
        case -4: return "internal error (-4)"
        default: return "unknown error (\(code))"
        }
    }
}
