// swift-tools-version: 5.9
import PackageDescription

let package = Package(
  name: "KedvioBar",
  platforms: [.macOS(.v14)],
  products: [.executable(name: "KedvioBar", targets: ["KedvioBar"])],
  targets: [
    .executableTarget(name: "KedvioBar")
  ]
)
