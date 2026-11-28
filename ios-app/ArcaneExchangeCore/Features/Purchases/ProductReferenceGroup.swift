import APIClient

/// The references of a set that share a type, as the pickers list them.
package struct ProductReferenceGroup: Identifiable {
    package let type: SealedProductType
    package let references: [ProductReference]

    package var id: SealedProductType {
        type
    }

    /// The references by type, in the order of the types, each in the order of the API.
    package static func groups(of references: [ProductReference]) -> [ProductReferenceGroup] {
        SealedProductType.allCases.compactMap { type in
            let group = references.filter { $0.product_type == type }
            return group.isEmpty ? nil : ProductReferenceGroup(type: type, references: group)
        }
    }
}
