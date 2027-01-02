cask "truehalo" do
  version "0.5.0"
  sha256 "d9adaa6e5e6a038682ab23b20ab74ce5a48742cb43c819e02d2c3d7a889d6360"

  url "https://github.com/Neksand/TrueHalo/releases/download/v#{version}/TrueHalo-#{version}-Installer.dmg"
  name "TrueHalo"
  desc "Native, privacy-first AI screen overlay powered by Rust and Tauri 2"
  homepage "https://neksand.github.io/TrueHalo/"

  depends_on arch: :arm64
  depends_on macos: ">= :ventura"

  app "TrueHalo.app"

  postflight do
    system_command "/usr/bin/xattr",
                   args: ["-dr", "com.apple.quarantine", "#{appdir}/TrueHalo.app"],
                   must_succeed: false
  end

  zap trash: [
    "~/Library/Application Support/com.truehalo.desktop",
    "~/Library/Caches/com.truehalo.desktop",
    "~/Library/Logs/TrueHalo",
  ]
end
