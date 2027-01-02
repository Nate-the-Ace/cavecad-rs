// Paper survey notes scanned with the iPad's or iPhone's camera: Apple's document scanner (VisionKit) finds each page's
// edges, crops to it and straightens it. Every page is written as a JPEG in the folder the app names and stays there
// until the page says the cave has it: a scanned page has no other original.

import UIKit
import VisionKit

final class PageScanner: NSObject, VNDocumentCameraViewControllerDelegate {
  static var available: Bool { VNDocumentCameraViewController.isSupported }

  private let dir: URL
  private let done: (Result<[String: Any], Error>) -> Void

  /// `done` gets the names of the files written (none: cancelled) and how many pages could not be written.
  init(dir: URL, done: @escaping (Result<[String: Any], Error>) -> Void) {
    self.dir = dir
    self.done = done
  }

  func open(over vc: UIViewController) {
    let camera = VNDocumentCameraViewController()
    camera.delegate = self
    camera.modalPresentationStyle = .fullScreen
    vc.present(camera, animated: true)
  }

  func documentCameraViewController(_ controller: VNDocumentCameraViewController, didFinishWith scan: VNDocumentCameraScan) {
    controller.dismiss(animated: true)
    DispatchQueue.global(qos: .userInitiated).async { [self] in
      var names: [String] = []
      var missed = 0
      var why: Error?
      for i in 0..<scan.pageCount {
        // one page in memory at a time: each is a full camera picture
        autoreleasepool {
          let name = "cavecad-page-\(UUID().uuidString).jpg"
          do {
            guard let jpeg = scan.imageOfPage(at: i).jpegData(compressionQuality: 0.85) else { throw CocoaError(.fileWriteUnknown) }
            try jpeg.write(to: dir.appendingPathComponent(name), options: .atomic)
            names.append(name)
          } catch {
            missed += 1
            why = error
          }
        }
      }
      let result: Result<[String: Any], Error>
      if names.isEmpty, let why { result = .failure(why) } else { result = .success(["pages": names, "missed": missed]) }
      DispatchQueue.main.async { self.done(result) }
    }
  }

  func documentCameraViewControllerDidCancel(_ controller: VNDocumentCameraViewController) {
    controller.dismiss(animated: true)
    done(.success(["pages": [String](), "missed": 0]))
  }

  func documentCameraViewController(_ controller: VNDocumentCameraViewController, didFailWithError error: Error) {
    controller.dismiss(animated: true)
    done(.failure(error))
  }
}
