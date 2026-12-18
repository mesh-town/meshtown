import SwiftUI

/// The bar under the page: what the node does and what the app cannot do.
/// An optional button sits next to the text.
struct StatusBar: View {
    let text: String
    var button: (title: String, action: () -> Void)?

    var body: some View {
        HStack {
            Text(text).font(.footnote)
            if let button = button {
                Button(button.title, action: button.action).buttonStyle(.bordered)
            }
        }
        .frame(maxWidth: .infinity)
        .padding(8)
        .background(Color(.secondarySystemBackground))
    }
}
