import Foundation

/// The identity of an Impression: a set and a collector number, whatever the language and the finish.
/// The set is upper-cased, so two ids of the same impression are always equal.
package struct ImpressionId: Codable, Hashable, Sendable {
    package let set: String
    package let number: String

    package init(set: String, number: String) {
        self.set = set.uppercased()
        self.number = number
    }

    private enum CodingKeys: String, CodingKey {
        case set, number
    }

    package init(from decoder: any Decoder) throws {
        let container = try decoder.container(keyedBy: CodingKeys.self)
        try self.init(set: container.decode(String.self, forKey: .set),
                      number: container.decode(String.self, forKey: .number))
    }
}
