import AuthenticationServices
import Foundation
import Photos
import Security
import Tauri
import UIKit
import WebKit

enum AccountSessionLanguage {
  private static let prefKey = "maam_ui_english"
  static var english: Bool = {
    if UserDefaults.standard.object(forKey: prefKey) != nil {
      return UserDefaults.standard.bool(forKey: prefKey)
    }
    return Locale.preferredLanguages.first?.hasPrefix("zh") != true
  }()

  static func setEnglish(_ value: Bool) {
    self.english = value
    UserDefaults.standard.set(value, forKey: prefKey)
  }

  static func text(_ chinese: String, _ english: String) -> String {
    return self.english ? english : chinese
  }

  static func localizeTitle(_ raw: String) -> String {
    guard self.english else { return raw }
    return raw
      .replacingOccurrences(of: "\u{5C0F}\u{8C46} · \u{8C46}\u{5305}", with: "Xiaodou · Doubao")
      .replacingOccurrences(of: "\u{5C0F}\u{8C46}", with: "Xiaodou")
      .replacingOccurrences(of: "\u{5DF2}\u{767B}\u{5F55}\u{8D26}\u{53F7}", with: "Signed-in account")
  }
}

private struct UiLanguageArgs: Decodable {
  let english: Bool
}

private struct SubscribeEventsArgs: Decodable {
  let channel: Channel
}

private struct OpenSessionArgs: Decodable {
  let providerId: String
  let providerName: String
  let uuid: String
  let alias: String
  let autoAlias: Bool
  let entryUrl: String
  let allowedHosts: [String]
  let proxyUrl: String?
  let timezone: String?
  let timezoneInitScript: String?
  let switchSeq: UInt64
  let viewInstanceId: UInt64
  let isColdStart: Bool
  let desktopBridgeScript: String?
}

private struct EvalJsArgs: Decodable {
  let switchSeq: UInt64
  let script: String
}

private struct UpdateTitleArgs: Decodable {
  let switchSeq: UInt64
  let title: String
}

private struct CloseSessionArgs: Decodable {
  let switchSeq: UInt64
}

private struct DeleteProfileArgs: Decodable {
  let uuid: String
}

private struct CopyProfileCookieArgs: Decodable {
  let uuid: String
  let url: String
  let text: String?
}

private struct MobileCookieSpecArg: Decodable {
  let name: String
  let value: String
  let domain: String
  let path: String
  let secure: Bool
  let httpOnly: Bool
  let sameSite: String?
  let maxAgeSecs: Int64?
}

private struct ImportProfileCookiesArgs: Decodable {
  let uuid: String
  let url: String
  let cookies: [String]
  let cookieSpecs: [MobileCookieSpecArg]?
  let clearHosts: [String]?
}

private struct ExportProfileCookiesArgs: Decodable {
  let uuid: String
  let allowedHosts: [String]
  let urls: [String]?
}

private struct ExportedCookieItem: Encodable {
  let name: String
  let value: String
  let domain: String
  let path: String
  let secure: Bool
  let httpOnly: Bool
  let sameSite: String?
  let maxAgeSecs: Int64?
}

private struct ExportProfileCookiesResult: Encodable {
  let cookies: [ExportedCookieItem]
}

private struct OpenExternalUrlArgs: Decodable {
  let url: String
}

private struct AuthenticateWebSessionArgs: Decodable {
  let url: String
  let callbackScheme: String
  let ephemeral: Bool?
}

private struct AuthenticateWebSessionResult: Encodable {
  let callbackUrl: String
}

private struct FetchTextArgs: Decodable {
  let url: String
  let userAgent: String
  let accept: String?
}

private struct HttpRequestArgs: Decodable {
  let method: String
  let url: String
  let headers: [String: String]?
  let body: String?
}

private struct CapabilitiesResult: Encodable {
  let multiProfileSupported: Bool
  let profileNames: [String]
}

private struct FetchTextResult: Encodable {
  let status: UInt16
  let body: String
}

private struct ScanQrCodeResult: Encodable {
  let content: String
  let cancelled: Bool
}

private struct DeviceIdentityResult: Encodable {
  let deviceId: String
  let deviceName: String
}

private struct SaveDownloadArgs: Decodable {
  let source: String
  let filename: String
  let mimeType: String
}

private struct SaveDownloadResult: Encodable {
  let location: String
}

enum IosMediaSaver {
  enum MediaKind {
    case image
    case video
  }

  static func photoLibraryMediaKind(mimeType: String, pathExtension: String) -> MediaKind? {
    let cleanMime = mimeType.split(separator: ";", maxSplits: 1).first
      .map { String($0).trimmingCharacters(in: .whitespacesAndNewlines).lowercased() } ?? ""
    if cleanMime.hasPrefix("image/") {
      if cleanMime != "image/svg+xml" && cleanMime != "image/x-icon" && cleanMime != "image/vnd.microsoft.icon" {
        return .image
      }
      return nil
    }
    if cleanMime.hasPrefix("video/") {
      return .video
    }
    let ext = pathExtension.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
    if ["png", "jpg", "jpeg", "gif", "webp", "heic", "heif", "bmp"].contains(ext) {
      return .image
    }
    if ["mp4", "mov", "m4v", "3gp", "webm"].contains(ext) {
      return .video
    }
    return nil
  }

  static func saveMediaFileToPhotoLibrary(fileUrl: URL, kind: MediaKind, completion: @escaping (Bool) -> Void) {
    let hasAddUsage = (Bundle.main.object(forInfoDictionaryKey: "NSPhotoLibraryAddUsageDescription") as? String)?
      .trimmingCharacters(in: .whitespacesAndNewlines).isEmpty == false
    let hasFullUsage = (Bundle.main.object(forInfoDictionaryKey: "NSPhotoLibraryUsageDescription") as? String)?
      .trimmingCharacters(in: .whitespacesAndNewlines).isEmpty == false

    let performSave: () -> Void = {
      switch kind {
      case .image:
        PHPhotoLibrary.shared().performChanges({
          PHAssetChangeRequest.creationRequestForAssetFromImage(atFileURL: fileUrl)
        }) { success, _ in
          if success {
            DispatchQueue.main.async {
              completion(true)
            }
            return
          }
          guard let image = UIImage(contentsOfFile: fileUrl.path) else {
            DispatchQueue.main.async {
              completion(false)
            }
            return
          }
          PHPhotoLibrary.shared().performChanges({
            PHAssetChangeRequest.creationRequestForAsset(from: image)
          }) { fallbackSuccess, _ in
            DispatchQueue.main.async {
              completion(fallbackSuccess)
            }
          }
        }
      case .video:
        PHPhotoLibrary.shared().performChanges({
          PHAssetChangeRequest.creationRequestForAssetFromVideo(atFileURL: fileUrl)
        }) { success, _ in
          DispatchQueue.main.async {
            completion(success)
          }
        }
      }
    }
    if #available(iOS 14, *) {
      guard hasAddUsage else {
        DispatchQueue.main.async { completion(false) }
        return
      }
      let status = PHPhotoLibrary.authorizationStatus(for: .addOnly)
      if status == .authorized || status == .limited {
        performSave()
      } else if status == .notDetermined {
        PHPhotoLibrary.requestAuthorization(for: .addOnly) { next in
          if next == .authorized || next == .limited {
            performSave()
          } else {
            DispatchQueue.main.async { completion(false) }
          }
        }
      } else {
        DispatchQueue.main.async { completion(false) }
      }
    } else {
      guard hasFullUsage else {
        DispatchQueue.main.async { completion(false) }
        return
      }
      let status = PHPhotoLibrary.authorizationStatus()
      if status == .authorized {
        performSave()
      } else if status == .notDetermined {
        PHPhotoLibrary.requestAuthorization { next in
          if next == .authorized {
            performSave()
          } else {
            DispatchQueue.main.async { completion(false) }
          }
        }
      } else {
        DispatchQueue.main.async { completion(false) }
      }
    }
  }

  static func presentShareSheet(fileUrl: URL, from presenter: UIViewController) {
    DispatchQueue.main.async {
      guard presenter.viewIfLoaded?.window != nil,
            !presenter.isBeingDismissed,
            presenter.presentedViewController == nil else { return }
      let activity = UIActivityViewController(activityItems: [fileUrl], applicationActivities: nil)
      if let pop = activity.popoverPresentationController {
        pop.sourceView = presenter.view
        pop.sourceRect = CGRect(
          x: presenter.view.bounds.midX,
          y: presenter.view.bounds.midY,
          width: 1,
          height: 1
        )
        pop.permittedArrowDirections = []
      }
      presenter.present(activity, animated: true)
    }
  }
}

@_cdecl("init_plugin_account_session")
func initPlugin() -> Plugin {
  return AccountSessionPlugin()
}

public class AccountSessionPlugin: Plugin {
  private weak var hostWebView: WKWebView?
  private weak var hostWebViewSuperview: UIView?
  private var hostWebViewConstraints: [NSLayoutConstraint] = []
  private var orientationObserver: NSObjectProtocol?
  private var activeObserver: NSObjectProtocol?
  private var cookieOpQueue: [(@escaping () -> Void) -> Void] = []
  private var cookieOpRunning = false
  private var lastHostReloadAt: TimeInterval = 0

  private func enqueueCookieOp(_ op: @escaping (@escaping () -> Void) -> Void) {
    DispatchQueue.main.async {
      self.cookieOpQueue.append(op)
      self.drainCookieOpQueue()
    }
  }

  private func drainCookieOpQueue() {
    if cookieOpRunning || cookieOpQueue.isEmpty {
      return
    }
    cookieOpRunning = true
    let next = cookieOpQueue.removeFirst()
    next { [weak self] in
      DispatchQueue.main.async {
        self?.cookieOpRunning = false
        self?.drainCookieOpQueue()
      }
    }
  }

  private static func mergeCookies(primary: [HTTPCookie], fallback: [HTTPCookie]) -> [HTTPCookie] {
    if fallback.isEmpty { return primary }
    if primary.isEmpty { return fallback }
    var result: [HTTPCookie] = []
    var seen = Set<String>()
    for cookie in primary {
      let key = "\(cookie.name)\u{0}\(cookie.domain.lowercased())\u{0}\(cookie.path)"
      if seen.insert(key).inserted {
        result.append(cookie)
      }
    }
    let now = Date()
    for cookie in fallback {
      if let exp = cookie.expiresDate, exp <= now { continue }
      let key = "\(cookie.name)\u{0}\(cookie.domain.lowercased())\u{0}\(cookie.path)"
      if seen.insert(key).inserted {
        result.append(cookie)
      }
    }
    return result
  }

  deinit {
    if let observer = orientationObserver {
      NotificationCenter.default.removeObserver(observer)
    }
    if let observer = activeObserver {
      NotificationCenter.default.removeObserver(observer)
    }
  }

  private static func shellBackgroundColor(themeOverride: String? = nil) -> UIColor {
    if themeOverride == "dark" {
      return UIColor(red: 17.0 / 255.0, green: 17.0 / 255.0, blue: 17.0 / 255.0, alpha: 1.0)
    }
    if themeOverride == "light" {
      return UIColor(red: 237.0 / 255.0, green: 237.0 / 255.0, blue: 237.0 / 255.0, alpha: 1.0)
    }
    return UIColor { traitCollection in
      if traitCollection.userInterfaceStyle == .dark {
        return UIColor(red: 17.0 / 255.0, green: 17.0 / 255.0, blue: 17.0 / 255.0, alpha: 1.0)
      }
      return UIColor(red: 237.0 / 255.0, green: 237.0 / 255.0, blue: 237.0 / 255.0, alpha: 1.0)
    }
  }

  private static func applyShellBackgroundColor(_ bgColor: UIColor, to wv: WKWebView) {
    wv.backgroundColor = bgColor
    wv.scrollView.backgroundColor = bgColor
    if #available(iOS 15.0, *) {
      wv.underPageBackgroundColor = bgColor
    }
    wv.superview?.backgroundColor = bgColor
  }

  private func applyHostWebViewLayout(_ webview: WKWebView, notifyResize: Bool = false) {
    let apply = { [weak self, weak webview] in
      guard let self = self, let wv = webview else { return }
      let bgColor = Self.shellBackgroundColor()
      wv.scrollView.contentInsetAdjustmentBehavior = .never
      if wv.scrollView.contentInset != .zero {
        wv.scrollView.contentInset = .zero
      }
      if wv.scrollView.scrollIndicatorInsets != .zero {
        wv.scrollView.scrollIndicatorInsets = .zero
      }
      wv.scrollView.bounces = false
      Self.applyShellBackgroundColor(bgColor, to: wv)

      if let superview = wv.superview {
        if let window = wv.window, superview.frame != window.bounds {
          superview.frame = window.bounds
        }
        if self.hostWebViewSuperview !== superview || self.hostWebViewConstraints.isEmpty {
          NSLayoutConstraint.deactivate(self.hostWebViewConstraints)
          wv.translatesAutoresizingMaskIntoConstraints = false
          let constraints = [
            wv.topAnchor.constraint(equalTo: superview.topAnchor),
            wv.bottomAnchor.constraint(equalTo: superview.bottomAnchor),
            wv.leadingAnchor.constraint(equalTo: superview.leadingAnchor),
            wv.trailingAnchor.constraint(equalTo: superview.trailingAnchor)
          ]
          NSLayoutConstraint.activate(constraints)
          self.hostWebViewConstraints = constraints
          self.hostWebViewSuperview = superview
        }
        superview.setNeedsLayout()
        superview.layoutIfNeeded()
        wv.setNeedsLayout()
        wv.layoutIfNeeded()
      }

      if wv.scrollView.contentOffset != .zero {
        wv.scrollView.setContentOffset(.zero, animated: false)
      }
      if notifyResize {
        wv.evaluateJavaScript("window.dispatchEvent(new Event('resize')); (document.body && document.body.children.length > 0) ? (document.documentElement.dataset.theme || 'ok') : '__EMPTY__'") { [weak self, weak wv] result, error in
          guard let self = self, let wv = wv else { return }
          if error != nil || (result as? String) == "__EMPTY__" {
            let now = Date().timeIntervalSince1970
            if now - self.lastHostReloadAt >= 4.0, wv.url != nil, !wv.isLoading {
              self.lastHostReloadAt = now
              DispatchQueue.main.async {
                wv.reload()
              }
            }
            return
          }
          guard let theme = result as? String, theme == "dark" || theme == "light" else { return }
          let themedBg = Self.shellBackgroundColor(themeOverride: theme)
          Self.applyShellBackgroundColor(themedBg, to: wv)
        }
      }
    }

    if Thread.isMainThread {
      apply()
    } else {
      DispatchQueue.main.async(execute: apply)
    }
  }

  private func relayoutHostWebView(notifyResize: Bool = false) {
    let run = { [weak self] in
      guard let self = self, let wv = self.hostWebView else { return }
      self.applyHostWebViewLayout(wv, notifyResize: notifyResize)
    }
    if Thread.isMainThread {
      run()
    } else {
      DispatchQueue.main.async(execute: run)
    }
  }

  @objc public override func load(webview: WKWebView) {
    let setup = { [weak self, weak webview] in
      guard let self = self, let webview = webview else { return }
      self.hostWebView = webview
      self.applyHostWebViewLayout(webview, notifyResize: false)

      if self.orientationObserver == nil {
        self.orientationObserver = NotificationCenter.default.addObserver(
          forName: UIDevice.orientationDidChangeNotification,
          object: nil,
          queue: .main
        ) { [weak self] _ in
          self?.relayoutHostWebView(notifyResize: true)
          DispatchQueue.main.asyncAfter(deadline: .now() + 0.15) {
            self?.relayoutHostWebView(notifyResize: true)
          }
          DispatchQueue.main.asyncAfter(deadline: .now() + 0.35) {
            self?.relayoutHostWebView(notifyResize: true)
          }
        }
      }

      if self.activeObserver == nil {
        self.activeObserver = NotificationCenter.default.addObserver(
          forName: UIApplication.didBecomeActiveNotification,
          object: nil,
          queue: .main
        ) { [weak self] _ in
          self?.relayoutHostWebView(notifyResize: true)
          AccountSessionCoordinator.shared.emitAppForegrounded()
        }
      }

      DispatchQueue.main.asyncAfter(deadline: .now() + 0.05) { [weak self] in
        self?.relayoutHostWebView(notifyResize: true)
      }
      DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) { [weak self] in
        self?.relayoutHostWebView(notifyResize: true)
      }
      DispatchQueue.main.asyncAfter(deadline: .now() + 0.5) { [weak self] in
        self?.relayoutHostWebView(notifyResize: true)
      }
    }

    if Thread.isMainThread {
      setup()
    } else {
      DispatchQueue.main.async(execute: setup)
    }
  }

  @objc public func setUiLanguage(_ invoke: Invoke) {
    do {
      let args = try invoke.parseArgs(UiLanguageArgs.self)
      DispatchQueue.main.async {
        AccountSessionLanguage.setEnglish(args.english)
        invoke.resolve()
      }
    } catch {
      invoke.reject(error.localizedDescription)
    }
  }

  @objc public func setUiTheme(_ invoke: Invoke) {
    invoke.resolve([:])
  }

  @objc public func subscribeEvents(_ invoke: Invoke) {
    do {
      let args = try invoke.parseArgs(SubscribeEventsArgs.self)
      AccountSessionCoordinator.shared.setEventChannel(args.channel)
      invoke.resolve()
    } catch {
      invoke.reject(AccountSessionLanguage.text(
        "\u{8BA2}\u{9605}\u{4E8B}\u{4EF6}\u{901A}\u{9053}\u{5931}\u{8D25}: \(error.localizedDescription)",
        "Failed to subscribe to session events: \(error.localizedDescription)"
      ))
    }
  }

  @objc public func checkCapabilities(_ invoke: Invoke) {
    DispatchQueue.main.async {
      if #available(iOS 17.0, *) {
        WKWebsiteDataStore.fetchAllDataStoreIdentifiers { uuids in
          let names = uuids.map { $0.uuidString.lowercased() }
          invoke.resolve(CapabilitiesResult(multiProfileSupported: true, profileNames: names))
        }
      } else {
        let names = LegacyCookieVault.shared.listProfileUuids()
        invoke.resolve(CapabilitiesResult(multiProfileSupported: true, profileNames: names))
      }
    }
  }

  @objc public func openAccountSession(_ invoke: Invoke) {
    do {
      let args = try invoke.parseArgs(OpenSessionArgs.self)
      let spec = MobileAccountSessionSpec(
        providerId: args.providerId,
        providerName: args.providerName,
        uuid: args.uuid.lowercased(),
        alias: args.alias,
        autoAlias: args.autoAlias,
        entryUrl: args.entryUrl,
        allowedHosts: args.allowedHosts,
        proxyUrl: args.proxyUrl,
        timezone: args.timezone,
        timezoneInitScript: args.timezoneInitScript,
        switchSeq: args.switchSeq,
        viewInstanceId: args.viewInstanceId,
        isColdStart: args.isColdStart,
        desktopBridgeScript: args.desktopBridgeScript
      )
      guard let parsedUuid = UUID(uuidString: spec.uuid) else {
        invoke.reject(AccountSessionLanguage.text("\u{8D26}\u{53F7}\u{8D44}\u{6599} UUID \u{65E0}\u{6548}", "Invalid account profile UUID"))
        return
      }

      DispatchQueue.main.async {
        let proceedOpen = {
          let existing = AccountSessionCoordinator.shared.beginSession(spec)
          guard AccountSessionCoordinator.shared.isCurrent(spec.switchSeq, spec.viewInstanceId) else {
            invoke.reject(AccountSessionLanguage.text("\u{5207}\u{6362}\u{8BF7}\u{6C42}\u{5DF2}\u{8FC7}\u{671F}", "Switch request expired"))
            return
          }
          if let vc = existing, vc.presentingViewController != nil || vc.view.window != nil {
            vc.bindSessionSpec(spec)
            invoke.resolve()
            return
          }
          guard let hostVC = self.resolvePresenterViewController(),
                hostVC.presentedViewController == nil,
                !hostVC.isBeingDismissed,
                !hostVC.isBeingPresented else {
            invoke.reject(AccountSessionLanguage.text("\u{5F53}\u{524D}\u{9875}\u{9762}\u{6B63}\u{5728}\u{5207}\u{6362}，\u{8BF7}\u{7A0D}\u{540E}\u{91CD}\u{8BD5}", "A view transition is in progress, please retry"))
            return
          }
          let vc = AccountWebViewController(initialSpec: spec)
          vc.modalPresentationStyle = .fullScreen
          AccountSessionCoordinator.shared.attachController(vc)
          hostVC.present(vc, animated: true) {
            invoke.resolve()
          }
        }

        if spec.isColdStart {
          if #available(iOS 17.0, *) {
            WKWebsiteDataStore.fetchAllDataStoreIdentifiers { uuids in
              let found = uuids.contains { $0 == parsedUuid }
              if !found {
                invoke.reject(AccountSessionLanguage.text("\u{5DF2}\u{63D0}\u{4EA4}\u{8D26}\u{53F7}\u{7684} Profile \u{4E0D}\u{5B58}\u{5728}", "Account profile does not exist"))
                return
              }
              proceedOpen()
            }
          } else {
            if !LegacyCookieVault.shared.hasProfile(uuid: spec.uuid) {
              invoke.reject(AccountSessionLanguage.text("\u{5DF2}\u{63D0}\u{4EA4}\u{8D26}\u{53F7}\u{7684} Profile \u{4E0D}\u{5B58}\u{5728}", "Account profile does not exist"))
              return
            }
            proceedOpen()
          }
        } else {
          proceedOpen()
        }
      }
    } catch {
      invoke.reject(AccountSessionLanguage.text(
        "\u{89E3}\u{6790}\u{4F1A}\u{8BDD}\u{53C2}\u{6570}\u{5931}\u{8D25}: \(error.localizedDescription)",
        "Invalid session arguments: \(error.localizedDescription)"
      ))
    }
  }

  @objc public func updateAccountTitle(_ invoke: Invoke) {
    do {
      let args = try invoke.parseArgs(UpdateTitleArgs.self)
      DispatchQueue.main.async {
        AccountSessionCoordinator.shared.markCommittedAndReveal(args.switchSeq, title: args.title)
        invoke.resolve()
      }
    } catch {
      invoke.reject(AccountSessionLanguage.text("\u{66F4}\u{65B0}\u{6807}\u{9898}\u{53C2}\u{6570}\u{65E0}\u{6548}", "Invalid title update arguments"))
    }
  }

  @objc public func evalActiveWebviewJs(_ invoke: Invoke) {
    do {
      let args = try invoke.parseArgs(EvalJsArgs.self)
      DispatchQueue.main.async {
        if let wv = AccountSessionCoordinator.shared.activeWebViewForSwitchSeq(args.switchSeq) {
          wv.evaluateJavaScript(args.script, completionHandler: nil)
        }
        invoke.resolve()
      }
    } catch {
      invoke.reject("Invalid evalActiveWebviewJs arguments")
    }
  }

  @objc public func closeActiveSession(_ invoke: Invoke) {
    do {
      let args = try invoke.parseArgs(CloseSessionArgs.self)
      DispatchQueue.main.async {
        let controller = AccountSessionCoordinator.shared.invalidateAndClose(args.switchSeq)
        controller?.closeFromManager()
        invoke.resolve()
      }
    } catch {
      invoke.reject(AccountSessionLanguage.text("\u{5173}\u{95ED}\u{4F1A}\u{8BDD}\u{53C2}\u{6570}\u{65E0}\u{6548}", "Invalid close-session arguments"))
    }
  }

  @objc public func deleteProfile(_ invoke: Invoke) {
    do {
      let args = try invoke.parseArgs(DeleteProfileArgs.self)
      let normUuid = args.uuid.lowercased()
      guard let parsedUuid = UUID(uuidString: normUuid) else {
        invoke.reject(AccountSessionLanguage.text("\u{8D26}\u{53F7}\u{8D44}\u{6599} UUID \u{65E0}\u{6548}", "Invalid account profile UUID"))
        return
      }
      DispatchQueue.main.async {
        if AccountSessionCoordinator.shared.isUuidActive(normUuid) {
          invoke.reject(AccountSessionLanguage.text("\u{76EE}\u{6807} Profile \u{89C6}\u{56FE}\u{5C1A}\u{672A}\u{9500}\u{6BC1}", "Target profile view is still active"))
          return
        }
        if #available(iOS 17.0, *) {
          WKWebsiteDataStore.fetchAllDataStoreIdentifiers { uuids in
            guard uuids.contains(parsedUuid) else {
              LegacyCookieVault.shared.deleteProfile(uuid: normUuid)
              invoke.resolve()
              return
            }
            WKWebsiteDataStore.remove(forIdentifier: parsedUuid) { err in
              if let err = err {
                invoke.reject(AccountSessionLanguage.text(
                  "\u{5220}\u{9664} iOS \u{9694}\u{79BB}\u{8D44}\u{6599}\u{5931}\u{8D25}: \(err.localizedDescription)",
                  "Failed to delete iOS profile: \(err.localizedDescription)"
                ))
              } else {
                LegacyCookieVault.shared.deleteProfile(uuid: normUuid)
                invoke.resolve()
              }
            }
          }
        } else {
          LegacyCookieVault.shared.deleteProfile(uuid: normUuid)
          invoke.resolve()
        }
      }
    } catch {
      invoke.reject(AccountSessionLanguage.text("\u{5220}\u{9664}\u{8D44}\u{6599}\u{53C2}\u{6570}\u{65E0}\u{6548}", "Invalid delete-profile arguments"))
    }
  }

  private static func buildCopyCookieHeader(from cookies: [HTTPCookie], entryHost: String) -> String? {
    let now = Date()
    var pairs: [String] = []
    for cookie in cookies {
      if let exp = cookie.expiresDate, exp <= now {
        continue
      }
      let domain = cookie.domain.trimmingCharacters(in: CharacterSet(charactersIn: ".")).lowercased()
      if domain.isEmpty || entryHost == domain ||
          (cookie.domain.hasPrefix(".") && entryHost.hasSuffix("." + domain)) {
        pairs.append("\(cookie.name)=\(cookie.value)")
      }
    }
    return pairs.isEmpty ? nil : pairs.joined(separator: "; ")
  }

  private static func buildExportCookieItems(from cookies: [HTTPCookie], allowed: [String]) -> [ExportedCookieItem] {
    let now = Date()
    var items: [ExportedCookieItem] = []
    for cookie in cookies {
      if let exp = cookie.expiresDate, exp <= now {
        continue
      }
      let rawDomain = cookie.domain.lowercased()
      let normDomain = rawDomain.trimmingCharacters(in: CharacterSet(charactersIn: "."))
      if normDomain.isEmpty { continue }
      let matched = allowed.isEmpty || allowed.contains { ah in
        normDomain == ah || normDomain.hasSuffix("." + ah) || ah.hasSuffix("." + normDomain)
      }
      if !matched { continue }
      var maxAge: Int64? = nil
      if let exp = cookie.expiresDate {
        let secs = Int64(exp.timeIntervalSince(now))
        if secs > 0 {
          maxAge = min(secs, 365 * 86400)
        }
      }
      var sameSite: String? = nil
      if let ss = cookie.sameSitePolicy?.rawValue.lowercased() {
        if ss == "lax" || ss == "strict" || ss == "none" {
          sameSite = ss
        }
      }
      items.append(ExportedCookieItem(
        name: cookie.name,
        value: cookie.value,
        domain: rawDomain.hasPrefix(".") ? rawDomain : normDomain,
        path: cookie.path.isEmpty ? "/" : cookie.path,
        secure: cookie.isSecure,
        httpOnly: cookie.isHTTPOnly,
        sameSite: sameSite,
        maxAgeSecs: maxAge
      ))
    }
    return items
  }

  private static func parseIncomingCookies(
    args: ImportProfileCookiesArgs,
    defaultUrl: URL
  ) -> ([HTTPCookie], [(String, String, String)], Int) {
    var parsedCookies: [HTTPCookie] = []
    var invalidSpecCount = 0
    if let specs = args.cookieSpecs, !specs.isEmpty {
      for spec in specs {
        let name = spec.name.trimmingCharacters(in: .whitespacesAndNewlines)
        if name.isEmpty {
          invalidSpecCount += 1
          continue
        }
        let path = spec.path.isEmpty ? "/" : spec.path
        let domain = spec.domain.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        if domain.isEmpty {
          invalidSpecCount += 1
          continue
        }
        let ttl = min(max(spec.maxAgeSecs ?? 604800, 60), 365 * 86400)
        var props: [HTTPCookiePropertyKey: Any] = [
          .name: name,
          .value: spec.value,
          .path: path,
          .domain: domain,
          .expires: Date(timeIntervalSinceNow: TimeInterval(ttl)),
        ]
        if spec.secure {
          props[.secure] = "TRUE"
        }
        if spec.httpOnly {
          props[HTTPCookiePropertyKey("HttpOnly")] = "TRUE"
        }
        if let ss = spec.sameSite?.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() {
          if ss == "lax" {
            props[.sameSitePolicy] = HTTPCookieStringPolicy.sameSiteLax
          } else if ss == "strict" {
            props[.sameSitePolicy] = HTTPCookieStringPolicy.sameSiteStrict
          }
        }
        if let ck = HTTPCookie(properties: props) {
          parsedCookies.append(ck)
        } else {
          invalidSpecCount += 1
        }
      }
    } else {
      for header in args.cookies {
        let trimmed = header.trimmingCharacters(in: .whitespacesAndNewlines)
        if trimmed.isEmpty { continue }
        let targetUrl = Self.resolveTargetUrl(fromSetCookieHeader: trimmed, fallback: defaultUrl)
        let list = HTTPCookie.cookies(withResponseHeaderFields: ["Set-Cookie": trimmed], for: targetUrl)
        parsedCookies.append(contentsOf: list)
      }
    }
    var dedupedCookies: [HTTPCookie] = []
    var seenIndices: [String: Int] = [:]
    for cookie in parsedCookies {
      let scopeKey = "\(cookie.name)\u{0}\(cookie.domain.lowercased())\u{0}\(cookie.path)"
      if let existingIdx = seenIndices[scopeKey] {
        dedupedCookies[existingIdx] = cookie
      } else {
        seenIndices[scopeKey] = dedupedCookies.count
        dedupedCookies.append(cookie)
      }
    }
    let replaceConflicts = dedupedCookies.compactMap { cookie -> (String, String, String)? in
      let domain = cookie.domain.lowercased()
      let oppositeDomain = domain.hasPrefix(".") ? String(domain.dropFirst()) : "." + domain
      guard !dedupedCookies.contains(where: {
        $0.name == cookie.name && $0.domain.lowercased() == oppositeDomain && $0.path == cookie.path
      }) else { return nil }
      return (cookie.name, oppositeDomain, cookie.path)
    }
    return (dedupedCookies, replaceConflicts, invalidSpecCount)
  }

  private static func matchesClearHosts(domain: String, clearHosts: [String]) -> Bool {
    let cleanDom = domain.trimmingCharacters(in: CharacterSet(charactersIn: " .")).lowercased()
    if cleanDom.isEmpty { return false }
    return clearHosts.contains { host in
      let ch = host.trimmingCharacters(in: CharacterSet(charactersIn: " .")).lowercased()
      return !ch.isEmpty && (cleanDom == ch || cleanDom.hasSuffix("." + ch))
    }
  }

  private static func applyCookiesToStore(
    _ store: WKHTTPCookieStore,
    parsedCookies: [HTTPCookie],
    replaceConflicts: [(String, String, String)],
    clearHosts: [String],
    completion: @escaping (Bool) -> Void
  ) {
    store.getAllCookies { existing in
      let deleteGroup = DispatchGroup()
      for old in existing {
        let oldName = old.name
        let oldDom = old.domain.lowercased()
        let hitHost = !clearHosts.isEmpty && matchesClearHosts(domain: oldDom, clearHosts: clearHosts)
        if hitHost || replaceConflicts.contains(where: { $0.0 == oldName && $0.1 == oldDom && $0.2 == old.path }) {
          deleteGroup.enter()
          store.delete(old) {
            deleteGroup.leave()
          }
        }
      }
      deleteGroup.notify(queue: .main) {
        let setGroup = DispatchGroup()
        for cookie in parsedCookies {
          setGroup.enter()
          store.setCookie(cookie) {
            setGroup.leave()
          }
        }
        setGroup.notify(queue: .main) {
          store.getAllCookies { written in
            let now = Date()
            let activeExpected = parsedCookies.filter { expected in
              guard let exp = expected.expiresDate else { return true }
              return exp > now
            }
            if activeExpected.isEmpty {
              completion(true)
              return
            }
            let anyMatched = activeExpected.contains { expected in
              written.contains { actual in
                actual.name == expected.name && actual.value == expected.value
              }
            }
            completion(anyMatched)
          }
        }
      }
    }
  }

  @objc public func copyProfileCookie(_ invoke: Invoke) {
    do {
      let args = try invoke.parseArgs(CopyProfileCookieArgs.self)
      if let text = args.text, !text.isEmpty {
        DispatchQueue.main.async {
          UIPasteboard.general.setItems(
            [["public.utf8-plain-text": text]],
            options: [.localOnly: true]
          )
          invoke.resolve()
        }
        return
      }
      guard let parsedUuid = UUID(uuidString: args.uuid),
            let entryUrl = URL(string: args.url),
            let entryHost = entryUrl.host?.lowercased() else {
        invoke.reject(AccountSessionLanguage.text("\u{8D26}\u{53F7}\u{8D44}\u{6599}\u{6807}\u{8BC6}\u{6216}\u{5165}\u{53E3}\u{5730}\u{5740}\u{65E0}\u{6548}", "Invalid account ID or entry URL"))
        return
      }
      let normUuid = args.uuid.lowercased()

      enqueueCookieOp { done in
        let finishCopy: ([HTTPCookie]) -> Void = { cookies in
          guard let header = Self.buildCopyCookieHeader(from: cookies, entryHost: entryHost) else {
            invoke.reject(AccountSessionLanguage.text("\u{8BE5}\u{8D26}\u{53F7}\u{6682}\u{65E0}\u{53EF}\u{590D}\u{5236}\u{7684} Cookie，\u{8BF7}\u{5148}\u{767B}\u{5F55}", "No cookies to copy yet. Please sign in first."))
            done()
            return
          }
          UIPasteboard.general.setItems(
            [["public.utf8-plain-text": header]],
            options: [.localOnly: true]
          )
          invoke.resolve()
          done()
        }

        if #available(iOS 17.0, *) {
          let store = AccountSessionCoordinator.shared.activeWebViewIfMatching(uuid: normUuid)?.configuration.websiteDataStore
            ?? WKWebsiteDataStore(forIdentifier: parsedUuid)
          store.httpCookieStore.getAllCookies { cookies in
            _ = store
            if !cookies.isEmpty {
              LegacyCookieVault.shared.saveCookies(uuid: normUuid, cookies: cookies)
            }
            let fallback = LegacyCookieVault.shared.loadCookies(uuid: normUuid)
            finishCopy(Self.mergeCookies(primary: cookies, fallback: fallback))
          }
        } else if let activeWv = AccountSessionCoordinator.shared.activeWebViewIfMatching(uuid: normUuid) {
          activeWv.configuration.websiteDataStore.httpCookieStore.getAllCookies { cookies in
            if !cookies.isEmpty {
              LegacyCookieVault.shared.saveCookies(uuid: normUuid, cookies: cookies)
            }
            let fallback = LegacyCookieVault.shared.loadCookies(uuid: normUuid)
            finishCopy(Self.mergeCookies(primary: cookies, fallback: fallback))
          }
        } else {
          finishCopy(LegacyCookieVault.shared.loadCookies(uuid: normUuid))
        }
      }
    } catch {
      invoke.reject(AccountSessionLanguage.text(
        "\u{590D}\u{5236} Cookie \u{5931}\u{8D25}: \(error.localizedDescription)",
        "Failed to copy cookies: \(error.localizedDescription)"
      ))
    }
  }

  @objc public func importProfileCookies(_ invoke: Invoke) {
    do {
      let args = try invoke.parseArgs(ImportProfileCookiesArgs.self)
      guard let parsedUuid = UUID(uuidString: args.uuid),
            let defaultUrl = URL(string: args.url) else {
        invoke.reject(AccountSessionLanguage.text("\u{8D26}\u{53F7}\u{8D44}\u{6599}\u{6807}\u{8BC6}\u{6216}\u{670D}\u{52A1}\u{5730}\u{5740}\u{65E0}\u{6548}", "Invalid account ID or service URL"))
        return
      }
      let normUuid = args.uuid.lowercased()

      enqueueCookieOp { done in
        let (parsedCookies, replaceConflicts, _) = Self.parseIncomingCookies(args: args, defaultUrl: defaultUrl)
        if parsedCookies.isEmpty {
          invoke.reject(AccountSessionLanguage.text("\u{672A}\u{751F}\u{6210}\u{53EF}\u{5199}\u{5165} iOS \u{5BB9}\u{5668}\u{7684} Cookie，\u{8BF7}\u{68C0}\u{67E5}\u{7C98}\u{8D34}\u{683C}\u{5F0F}", "No valid cookies found for iOS profile. Check format."))
          done()
          return
        }

        let finish: (Bool) -> Void = { written in
          if written {
            invoke.resolve()
          } else {
            invoke.reject(AccountSessionLanguage.text(
              "\u{90E8}\u{5206} Cookie \u{672A}\u{5199}\u{5165} iOS \u{9694}\u{79BB}\u{8D44}\u{6599}",
              "Some cookies could not be saved to the iOS profile."
            ))
          }
          done()
        }
        let clearHosts = args.clearHosts ?? []
        if #available(iOS 17.0, *) {
          let store = WKWebsiteDataStore(forIdentifier: parsedUuid)
          try? LegacyCookieVault.shared.mergeAndSaveCookies(
            uuid: normUuid,
            incoming: parsedCookies,
            replaceConflicts: replaceConflicts,
            clearHosts: clearHosts
          )
          Self.applyCookiesToStore(
            store.httpCookieStore,
            parsedCookies: parsedCookies,
            replaceConflicts: replaceConflicts,
            clearHosts: clearHosts
          ) { written in
            _ = store
            finish(written)
          }
        } else {
          do {
            try LegacyCookieVault.shared.mergeAndSaveCookies(
              uuid: normUuid,
              incoming: parsedCookies,
              replaceConflicts: replaceConflicts,
              clearHosts: clearHosts
            )
          } catch {
            finish(false)
            return
          }
          if let activeWv = AccountSessionCoordinator.shared.activeWebViewIfMatching(uuid: normUuid) {
            Self.applyCookiesToStore(
              activeWv.configuration.websiteDataStore.httpCookieStore,
              parsedCookies: parsedCookies,
              replaceConflicts: replaceConflicts,
              clearHosts: clearHosts,
              completion: finish
            )
          } else {
            finish(true)
          }
        }
      }
    } catch {
      invoke.reject(AccountSessionLanguage.text(
        "\u{5BFC}\u{5165} Cookie \u{5931}\u{8D25}: \(error.localizedDescription)",
        "Failed to import cookies: \(error.localizedDescription)"
      ))
    }
  }

  @objc public func exportProfileCookies(_ invoke: Invoke) {
    do {
      let args = try invoke.parseArgs(ExportProfileCookiesArgs.self)
      guard let parsedUuid = UUID(uuidString: args.uuid) else {
        invoke.reject(AccountSessionLanguage.text("\u{8D26}\u{53F7}\u{8D44}\u{6599}\u{6807}\u{8BC6}\u{65E0}\u{6548}", "Invalid account profile ID"))
        return
      }
      let normUuid = args.uuid.lowercased()
      let allowed = args.allowedHosts
        .map { $0.trimmingCharacters(in: CharacterSet(charactersIn: ".")).lowercased() }
        .filter { !$0.isEmpty }
      enqueueCookieOp { done in
        let finishExport: ([HTTPCookie]) -> Void = { liveCookies in
          if !liveCookies.isEmpty {
            LegacyCookieVault.shared.saveCookies(uuid: normUuid, cookies: liveCookies)
          }
          let fallback = LegacyCookieVault.shared.loadCookies(uuid: normUuid)
          let merged = Self.mergeCookies(primary: liveCookies, fallback: fallback)
          let exported = Self.buildExportCookieItems(from: merged, allowed: allowed)
          invoke.resolve(ExportProfileCookiesResult(cookies: exported))
          done()
        }

        if #available(iOS 17.0, *) {
          let activeStore = AccountSessionCoordinator.shared.activeWebViewIfMatching(uuid: normUuid)?.configuration.websiteDataStore
          let store = activeStore ?? WKWebsiteDataStore(forIdentifier: parsedUuid)
          store.httpCookieStore.getAllCookies { cookies in
            let firstItems = Self.buildExportCookieItems(from: cookies, allowed: allowed)
            if !firstItems.isEmpty || activeStore != nil {
              _ = store
              finishExport(cookies)
              return
            }
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.25) {
              store.httpCookieStore.getAllCookies { retryCookies in
                _ = store
                finishExport(retryCookies)
              }
            }
          }
        } else if let activeWv = AccountSessionCoordinator.shared.activeWebViewIfMatching(uuid: normUuid) {
          activeWv.configuration.websiteDataStore.httpCookieStore.getAllCookies { cookies in
            finishExport(cookies)
          }
        } else {
          let cookies = LegacyCookieVault.shared.loadCookies(uuid: normUuid)
          invoke.resolve(ExportProfileCookiesResult(
            cookies: Self.buildExportCookieItems(from: cookies, allowed: allowed)
          ))
          done()
        }
      }
    } catch {
      invoke.reject(AccountSessionLanguage.text(
        "\u{5BFC}\u{51FA} Cookie \u{5931}\u{8D25}: \(error.localizedDescription)",
        "Failed to export cookies: \(error.localizedDescription)"
      ))
    }
  }

  @objc public func openExternalUrl(_ invoke: Invoke) {
    do {
      let args = try invoke.parseArgs(OpenExternalUrlArgs.self)
      guard let url = URL(string: args.url),
            let scheme = url.scheme?.lowercased(),
            scheme == "http" || scheme == "https" else {
        invoke.reject(AccountSessionLanguage.text("\u{4EC5}\u{5141}\u{8BB8}\u{6253}\u{5F00} http/https \u{5916}\u{90E8}\u{94FE}\u{63A5}", "Only http/https external URLs are allowed"))
        return
      }
      DispatchQueue.main.async {
        UIApplication.shared.open(url, options: [:]) { ok in
          if ok {
            invoke.resolve()
          } else {
            invoke.reject(AccountSessionLanguage.text("\u{65E0}\u{6CD5}\u{8C03}\u{7528} Safari \u{6253}\u{5F00}\u{94FE}\u{63A5}", "Failed to open URL in Safari"))
          }
        }
      }
    } catch {
      invoke.reject(AccountSessionLanguage.text("\u{65E0}\u{6548}\u{7684}\u{5916}\u{90E8}\u{94FE}\u{63A5}\u{53C2}\u{6570}", "Invalid external URL arguments"))
    }
  }

  private var activeAuthSession: ASWebAuthenticationSession?
  private var activeAuthAnchor: IosWebAuthPresentationAnchor?

  @objc public func authenticateWebSession(_ invoke: Invoke) {
    do {
      let args = try invoke.parseArgs(AuthenticateWebSessionArgs.self)
      guard let url = URL(string: args.url), url.scheme?.lowercased() == "https" else {
        invoke.reject(AccountSessionLanguage.text("\u{65E0}\u{6548}\u{7684}\u{8BA4}\u{8BC1}\u{5730}\u{5740}", "Invalid authorization URL"))
        return
      }
      let scheme = args.callbackScheme.trimmingCharacters(in: .whitespacesAndNewlines)
      guard !scheme.isEmpty else {
        invoke.reject(AccountSessionLanguage.text("\u{65E0}\u{6548}\u{7684}\u{56DE}\u{8C03} Scheme", "Invalid callback scheme"))
        return
      }
      DispatchQueue.main.async { [weak self] in
        guard let self = self else {
          invoke.reject(AccountSessionLanguage.text("\u{63D2}\u{4EF6}\u{5DF2}\u{91CA}\u{653E}", "Plugin deallocated"))
          return
        }
        let anchorWindow = UIApplication.shared.connectedScenes
          .compactMap { $0 as? UIWindowScene }
          .flatMap { $0.windows }
          .first { $0.isKeyWindow }
          ?? UIApplication.shared.connectedScenes
            .compactMap { $0 as? UIWindowScene }
            .flatMap { $0.windows }
            .first
        let anchor = IosWebAuthPresentationAnchor(window: anchorWindow)
        let session = ASWebAuthenticationSession(
          url: url,
          callbackURLScheme: scheme
        ) { [weak self] callbackURL, error in
          DispatchQueue.main.async {
            self?.activeAuthSession = nil
            self?.activeAuthAnchor = nil
          }
          if let callbackURL = callbackURL {
            invoke.resolve(AuthenticateWebSessionResult(callbackUrl: callbackURL.absoluteString))
            return
          }
          if let nsErr = error as NSError?,
             nsErr.domain == ASWebAuthenticationSessionErrorDomain,
             nsErr.code == ASWebAuthenticationSessionError.canceledLogin.rawValue {
            invoke.reject(AccountSessionLanguage.text("\u{5DF2}\u{53D6}\u{6D88}\u{7CFB}\u{7EDF}\u{6D4F}\u{89C8}\u{5668}\u{767B}\u{5F55}", "System browser sign-in cancelled"))
            return
          }
          invoke.reject(AccountSessionLanguage.text(
            "\u{7CFB}\u{7EDF}\u{6D4F}\u{89C8}\u{5668}\u{767B}\u{5F55}\u{5931}\u{8D25}: \(error?.localizedDescription ?? "\u{672A}\u{77E5}\u{9519}\u{8BEF}")",
            "System browser sign-in failed: \(error?.localizedDescription ?? "Unknown error")"
          ))
        }
        session.presentationContextProvider = anchor
        session.prefersEphemeralWebBrowserSession = args.ephemeral ?? true
        self.activeAuthAnchor = anchor
        self.activeAuthSession = session
        if !session.start() {
          self.activeAuthSession = nil
          self.activeAuthAnchor = nil
          invoke.reject(AccountSessionLanguage.text("\u{65E0}\u{6CD5}\u{62C9}\u{8D77} iOS \u{7CFB}\u{7EDF}\u{767B}\u{5F55}\u{7A97}", "Unable to start iOS sign-in session"))
        }
      }
    } catch {
      invoke.reject(AccountSessionLanguage.text("\u{89E3}\u{6790}\u{7CFB}\u{7EDF}\u{8BA4}\u{8BC1}\u{53C2}\u{6570}\u{5931}\u{8D25}", "Invalid auth session arguments"))
    }
  }

  @objc public func fetchText(_ invoke: Invoke) {
    do {
      let args = try invoke.parseArgs(FetchTextArgs.self)
      guard let url = URL(string: args.url),
            url.scheme?.lowercased() == "https" else {
        invoke.reject(AccountSessionLanguage.text("\u{4EC5}\u{5141}\u{8BB8} HTTPS \u{66F4}\u{65B0}\u{5730}\u{5740}", "Only HTTPS update URLs are allowed"))
        return
      }
      var req = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 20)
      if !args.userAgent.isEmpty {
        req.setValue(args.userAgent, forHTTPHeaderField: "User-Agent")
      }
      if let accept = args.accept, !accept.isEmpty {
        req.setValue(accept, forHTTPHeaderField: "Accept")
      }

      let delegate = HttpsOnlyRedirectDelegate()
      let session = URLSession(configuration: .ephemeral, delegate: delegate, delegateQueue: nil)
      let task = session.dataTask(with: req) { data, response, err in
        session.finishTasksAndInvalidate()
        if let err = err {
          invoke.reject(AccountSessionLanguage.text(
            "\u{7F51}\u{7EDC}\u{8BF7}\u{6C42}\u{5931}\u{8D25}: \(err.localizedDescription)",
            "Network request failed: \(err.localizedDescription)"
          ))
          return
        }
        guard let httpResp = response as? HTTPURLResponse,
              httpResp.url?.scheme?.lowercased() == "https" else {
          invoke.reject(AccountSessionLanguage.text("\u{66F4}\u{65B0}\u{54CD}\u{5E94}\u{91CD}\u{5B9A}\u{5411}\u{5230}\u{4E86}\u{975E} HTTPS \u{5730}\u{5740}", "Redirect to non-HTTPS URL rejected"))
          return
        }
        let payload = data ?? Data()
        if payload.count > 2 * 1024 * 1024 {
          invoke.reject(AccountSessionLanguage.text("\u{54CD}\u{5E94}\u{5185}\u{5BB9}\u{8FC7}\u{5927}", "Response body too large"))
          return
        }
        let body = String(data: payload, encoding: .utf8) ?? ""
        invoke.resolve(FetchTextResult(status: UInt16(httpResp.statusCode), body: body))
      }
      task.resume()
    } catch {
      invoke.reject(AccountSessionLanguage.text("\u{89E3}\u{6790}\u{7F51}\u{7EDC}\u{8BF7}\u{6C42}\u{53C2}\u{6570}\u{5931}\u{8D25}", "Invalid network request arguments"))
    }
  }

  @objc public func httpRequest(_ invoke: Invoke) {
    do {
      let args = try invoke.parseArgs(HttpRequestArgs.self)
      let method = args.method.uppercased()
      let allowedMethods: Set<String> = ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS", "MKCOL", "PROPFIND"]
      guard allowedMethods.contains(method) else {
        invoke.reject(AccountSessionLanguage.text("\u{4E0D}\u{652F}\u{6301}\u{7684} HTTP \u{65B9}\u{6CD5}", "Unsupported HTTP method"))
        return
      }
      guard let url = URL(string: args.url),
            let scheme = url.scheme?.lowercased() else {
        invoke.reject(AccountSessionLanguage.text("\u{65E0}\u{6548}\u{7684}\u{7F51}\u{7EDC}\u{8BF7}\u{6C42}\u{5730}\u{5740}", "Invalid request URL"))
        return
      }
      let allowLocalHttp = scheme == "http" && Self.isPrivateOrLocalHost(url.host ?? "")
      guard scheme == "https" || allowLocalHttp else {
        invoke.reject(AccountSessionLanguage.text("\u{4EC5}\u{5141}\u{8BB8} HTTPS \u{6216}\u{5C40}\u{57DF}\u{7F51}\u{5185}\u{7F51} WebDAV \u{5730}\u{5740}", "Only HTTPS or private LAN HTTP URLs are allowed"))
        return
      }
      var req = URLRequest(url: url, cachePolicy: .reloadIgnoringLocalCacheData, timeoutInterval: 30)
      req.httpMethod = method
      if let headers = args.headers {
        for (k, v) in headers {
          req.setValue(v, forHTTPHeaderField: k)
        }
      }
      if let body = args.body, method == "POST" || method == "PUT" || method == "PATCH" {
        req.httpBody = body.data(using: .utf8)
      }

      let delegate = NoRedirectDelegate()
      let session = URLSession(configuration: .ephemeral, delegate: delegate, delegateQueue: nil)
      let task = session.dataTask(with: req) { data, response, err in
        session.finishTasksAndInvalidate()
        if let err = err {
          invoke.reject(AccountSessionLanguage.text(
            "\u{7F51}\u{7EDC}\u{8BF7}\u{6C42}\u{5931}\u{8D25}: \(err.localizedDescription)",
            "Network request failed: \(err.localizedDescription)"
          ))
          return
        }
        guard let httpResp = response as? HTTPURLResponse else {
          invoke.reject(AccountSessionLanguage.text("\u{65E0}\u{6548}\u{7684} HTTP \u{54CD}\u{5E94}", "Invalid HTTP response"))
          return
        }
        if !allowLocalHttp && httpResp.url?.scheme?.lowercased() != "https" {
          invoke.reject(AccountSessionLanguage.text("\u{54CD}\u{5E94}\u{91CD}\u{5B9A}\u{5411}\u{5230}\u{4E86}\u{975E} HTTPS \u{5730}\u{5740}", "Redirect to non-HTTPS URL rejected"))
          return
        }
        let payload = data ?? Data()
        if payload.count > 24 * 1024 * 1024 {
          invoke.reject(AccountSessionLanguage.text("\u{54CD}\u{5E94}\u{5185}\u{5BB9}\u{8FC7}\u{5927}", "Response body too large"))
          return
        }
        let body = String(data: payload, encoding: .utf8) ?? ""
        invoke.resolve(FetchTextResult(status: UInt16(httpResp.statusCode), body: body))
      }
      task.resume()
    } catch {
      invoke.reject(AccountSessionLanguage.text("\u{89E3}\u{6790}\u{7F51}\u{7EDC}\u{8BF7}\u{6C42}\u{53C2}\u{6570}\u{5931}\u{8D25}", "Invalid network request arguments"))
    }
  }

  private static func isPrivateOrLocalHost(_ host: String) -> Bool {
    let lower = host.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
    if lower == "localhost" || lower.hasSuffix(".local") || lower == "127.0.0.1" || lower == "::1" || lower == "[::1]" {
      return true
    }
    let parts = lower.split(separator: ".").compactMap { Int($0) }
    guard parts.count == 4, parts.allSatisfy({ (0...255).contains($0) }) else {
      return false
    }
    if parts[0] == 10 || parts[0] == 127 {
      return true
    }
    if parts[0] == 192 && parts[1] == 168 {
      return true
    }
    if parts[0] == 172 && (16...31).contains(parts[1]) {
      return true
    }
    if parts[0] == 169 && parts[1] == 254 {
      return true
    }
    return false
  }

  @objc public func getDeviceIdentity(_ invoke: Invoke) {
    let service = "com.ldjx.accountmanager.device"
    let account = "stable_device_id"
    let stableId = Self.loadOrCreateKeychainDeviceId(service: service, account: account)
    DispatchQueue.main.async {
      let rawName = UIDevice.current.name.trimmingCharacters(in: .whitespacesAndNewlines)
      let model = UIDevice.current.model.trimmingCharacters(in: .whitespacesAndNewlines)
      let deviceName = !rawName.isEmpty ? rawName : (!model.isEmpty ? model : "iPhone")
      invoke.resolve(DeviceIdentityResult(deviceId: stableId, deviceName: deviceName))
    }
  }

  private static func loadOrCreateKeychainDeviceId(service: String, account: String) -> String {
    let query: [String: Any] = [
      kSecClass as String: kSecClassGenericPassword,
      kSecAttrService as String: service,
      kSecAttrAccount as String: account,
      kSecReturnData as String: true,
      kSecMatchLimit as String: kSecMatchLimitOne,
    ]
    var item: CFTypeRef?
    let status = SecItemCopyMatching(query as CFDictionary, &item)
    if status == errSecSuccess,
       let data = item as? Data,
       let existing = String(data: data, encoding: .utf8)?.trimmingCharacters(in: .whitespacesAndNewlines),
       existing.count >= 8 {
      return existing
    }

    let generated = "dev_ios_" + UUID().uuidString.replacingOccurrences(of: "-", with: "").lowercased().prefix(24)
    if let data = generated.data(using: .utf8) {
      let deleteQuery: [String: Any] = [
        kSecClass as String: kSecClassGenericPassword,
        kSecAttrService as String: service,
        kSecAttrAccount as String: account,
      ]
      SecItemDelete(deleteQuery as CFDictionary)
      let addQuery: [String: Any] = [
        kSecClass as String: kSecClassGenericPassword,
        kSecAttrService as String: service,
        kSecAttrAccount as String: account,
        kSecAttrAccessible as String: kSecAttrAccessibleAfterFirstUnlock,
        kSecValueData as String: data,
      ]
      SecItemAdd(addQuery as CFDictionary, nil)
    }
    return generated
  }

  @objc public func saveDownload(_ invoke: Invoke) {
    do {
      let args = try invoke.parseArgs(SaveDownloadArgs.self)
      let rawName = args.filename.split(whereSeparator: { $0 == "/" || $0 == "\\" }).last.map(String.init) ?? ""
      let cleanName = rawName.components(separatedBy: .controlCharacters)
        .joined()
        .trimmingCharacters(in: CharacterSet(charactersIn: " ."))
      guard !cleanName.isEmpty, cleanName != ".", cleanName != ".." else {
        invoke.reject(AccountSessionLanguage.text("\u{65E0}\u{6548}\u{7684}\u{6587}\u{4EF6}\u{540D}", "Invalid filename"))
        return
      }
      let fmCheck = FileManager.default
      let sourceUrl = URL(fileURLWithPath: args.source).resolvingSymlinksInPath().standardizedFileURL
      var isDir: ObjCBool = false
      let allowedRoots = [
        try? fmCheck.url(for: .applicationSupportDirectory, in: .userDomainMask, appropriateFor: nil, create: false),
        try? fmCheck.url(for: .cachesDirectory, in: .userDomainMask, appropriateFor: nil, create: false),
        try? fmCheck.url(for: .documentDirectory, in: .userDomainMask, appropriateFor: nil, create: false),
        fmCheck.temporaryDirectory,
      ].compactMap { $0?.resolvingSymlinksInPath().standardizedFileURL.path }
      let parentDir = sourceUrl.deletingLastPathComponent()
      let parentName = parentDir.lastPathComponent
      let inAllowedDir = (parentName == "media_cache" || parentName == "download_staging")
        && allowedRoots.contains(where: { root in
          let prefix = root.hasSuffix("/") ? root : root + "/"
          return parentDir.path.hasPrefix(prefix)
        })
      guard inAllowedDir, fmCheck.fileExists(atPath: sourceUrl.path, isDirectory: &isDir), !isDir.boolValue else {
        invoke.reject(AccountSessionLanguage.text("\u{7F13}\u{5B58}\u{6587}\u{4EF6}\u{4E0D}\u{5B58}\u{5728}", "Cached file not found"))
        return
      }
      DispatchQueue.global(qos: .userInitiated).async { [weak self] in
        do {
          let fm = FileManager.default
          let documents = try fm.url(for: .documentDirectory, in: .userDomainMask, appropriateFor: nil, create: true)
          let directory = documents.appendingPathComponent("Downloads", isDirectory: true)
          try fm.createDirectory(at: directory, withIntermediateDirectories: true)
          let baseUrl = URL(fileURLWithPath: cleanName)
          let stem = baseUrl.deletingPathExtension().lastPathComponent
          let suffix = baseUrl.pathExtension.isEmpty ? "" : ".\(baseUrl.pathExtension)"
          var counter = 0
          var destination: URL
          while true {
            let candidate = counter == 0 ? cleanName : "\(stem) (\(counter))\(suffix)"
            let url = directory.appendingPathComponent(candidate, isDirectory: false)
            do {
              try fm.copyItem(at: sourceUrl, to: url)
              destination = url
              break
            } catch let err as NSError
              where err.domain == NSCocoaErrorDomain && err.code == NSFileWriteFileExistsError
            {
              counter += 1
              continue
            }
          }
          let finalName = destination.lastPathComponent
          if let mediaKind = IosMediaSaver.photoLibraryMediaKind(
            mimeType: args.mimeType,
            pathExtension: destination.pathExtension
          ) {
            IosMediaSaver.saveMediaFileToPhotoLibrary(fileUrl: destination, kind: mediaKind) { savedToPhotos in
              if savedToPhotos {
                invoke.resolve(SaveDownloadResult(
                  location: AccountSessionLanguage.text("\u{76F8}\u{518C} & \u{6587}\u{4EF6}/\u{53E0}\u{53F7}/Downloads/\(finalName)", "Photos & Files/\u{53E0}\u{53F7}/Downloads/\(finalName)")
                ))
              } else {
                if let presenter = self?.resolvePresenterViewController() {
                  IosMediaSaver.presentShareSheet(fileUrl: destination, from: presenter)
                }
                invoke.resolve(SaveDownloadResult(location: "\u{53E0}\u{53F7}/Downloads/\(finalName)"))
              }
            }
          } else {
            invoke.resolve(SaveDownloadResult(location: "\u{53E0}\u{53F7}/Downloads/\(finalName)"))
          }
        } catch {
          invoke.reject(AccountSessionLanguage.text(
            "\u{4FDD}\u{5B58}\u{6587}\u{4EF6}\u{5931}\u{8D25}: \(error.localizedDescription)",
            "Could not save file: \(error.localizedDescription)"
          ))
        }
      }
    } catch {
      invoke.reject(AccountSessionLanguage.text("\u{89E3}\u{6790}\u{4FDD}\u{5B58}\u{53C2}\u{6570}\u{5931}\u{8D25}", "Invalid save arguments"))
    }
  }

  @objc public func scanQrCode(_ invoke: Invoke) {
    DispatchQueue.main.async { [weak self] in
      guard let self = self,
            let presenter = self.resolvePresenterViewController(),
            presenter.presentedViewController == nil,
            !presenter.isBeingDismissed,
            !presenter.isBeingPresented else {
        invoke.reject(AccountSessionLanguage.text("\u{65E0}\u{6CD5}\u{6253}\u{5F00}\u{626B}\u{7801}\u{754C}\u{9762}", "Could not open the QR scanner"))
        return
      }
      let vc = QrScannerViewController { content, cancelled, error in
        if let error = error {
          invoke.reject(error)
        } else if cancelled {
          invoke.resolve(ScanQrCodeResult(content: "", cancelled: true))
        } else {
          invoke.resolve(ScanQrCodeResult(content: content ?? "", cancelled: false))
        }
      }
      presenter.present(vc, animated: true)
    }
  }

  private func resolvePresenterViewController() -> UIViewController? {
    var topVC: UIViewController? = manager.viewController
    if topVC == nil {
      let scenes = UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }
      topVC = scenes
        .flatMap { $0.windows }
        .first { $0.isKeyWindow }?
        .rootViewController
    }
    while let presented = topVC?.presentedViewController {
      topVC = presented
    }
    return topVC
  }

  private static func resolveTargetUrl(fromSetCookieHeader header: String, fallback: URL) -> URL {
    for part in header.split(separator: ";").dropFirst() {
      let kv = part.trimmingCharacters(in: .whitespacesAndNewlines)
      if kv.lowercased().hasPrefix("domain=") {
        let rawDomain = String(kv.dropFirst("domain=".count))
          .trimmingCharacters(in: CharacterSet(charactersIn: " .\""))
        if !rawDomain.isEmpty, let url = URL(string: "https://\(rawDomain)/") {
          return url
        }
      }
    }
    return fallback
  }
}

private final class NoRedirectDelegate: NSObject, URLSessionTaskDelegate {
  func urlSession(
    _ session: URLSession,
    task: URLSessionTask,
    willPerformHTTPRedirection response: HTTPURLResponse,
    newRequest request: URLRequest,
    completionHandler: @escaping (URLRequest?) -> Void
  ) {
    completionHandler(nil)
  }
}

private final class IosWebAuthPresentationAnchor: NSObject, ASWebAuthenticationPresentationContextProviding {
  private weak var window: UIWindow?

  init(window: UIWindow?) {
    self.window = window
  }

  func presentationAnchor(for session: ASWebAuthenticationSession) -> ASPresentationAnchor {
    if let window = window {
      return window
    }
    return UIWindow()
  }
}

private final class HttpsOnlyRedirectDelegate: NSObject, URLSessionTaskDelegate {
  func urlSession(
    _ session: URLSession,
    task: URLSessionTask,
    willPerformHTTPRedirection response: HTTPURLResponse,
    newRequest request: URLRequest,
    completionHandler: @escaping (URLRequest?) -> Void
  ) {
    if request.url?.scheme?.lowercased() == "https" {
      completionHandler(request)
    } else {
      completionHandler(nil)
    }
  }
}
