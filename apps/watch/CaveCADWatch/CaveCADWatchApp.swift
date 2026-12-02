import SwiftUI

@main
struct CaveCADWatchApp: App {
  @State private var link = PhoneLink()

  var body: some Scene {
    WindowGroup {
      Pages().environment(link)
    }
  }
}
