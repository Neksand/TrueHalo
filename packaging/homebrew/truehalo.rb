cask "truehalo" do
  version "0.4.4"
  sha256 "f8477304557d79dd794b3fb2656d4554be77cc554bd5ce21b8272cab439b0cfb"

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
