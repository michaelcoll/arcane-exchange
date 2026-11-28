import APIClient

/// The references of a set that share a type, as the form lists them.
package struct ProductReferenceGroup: Identifiable {
    package let type: SealedProductType
    package let references: [ProductReference]

    package var id: SealedProductType {
        type
    }
}
