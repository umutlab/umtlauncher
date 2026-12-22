package net.legacylauncher.gradle

data class PortableWinJreInfo(val url: String, val sha256: String)
data class PortableWinArchPackageInfo(val arch: String, val jre: PortableWinJreInfo) {
    val archCapitalized = arch.replaceFirstChar { if (it.isLowerCase()) it.titlecase() else it.toString() }
    val downloadTaskName = "download$archCapitalized"
    val verifyTaskName = "verify$archCapitalized"
}

val PORTABLE_WIN_ARCHITECTURES = listOf(
    PortableWinArchPackageInfo(
        "x64",
        PortableWinJreInfo(
            "https://cdn.azul.com/zulu/bin/zulu21.54.201-ca-fx-jre21.0.13.1-win_x64.zip",
            "95427167f1ccec2c95a5b6a18bd7a23fdb9bdd938c79a4870cbbca9400c40e74",
        )
    ),
    PortableWinArchPackageInfo(
        "arm64",
        PortableWinJreInfo(
            "https://github.com/adoptium/temurin21-binaries/releases/download/jdk-21.0.12.1%2B1/OpenJDK21U-jre_aarch64_windows_hotspot_21.0.12.1_1.zip",
            "e82cc17e0bf89a25b0b0ed106d072f2ea420587d0a6870534b71b1dce3ae28c3"
        )
    )
)
