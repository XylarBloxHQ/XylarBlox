pragma Singleton
import QtQuick

QtObject {
    readonly property var selected: Backend.state.theme || ({})
    readonly property var palette: selected.id === "system" ? (Backend.state.systemPalette || selected) : selected
    readonly property bool dark: palette.dark !== false
    readonly property color bg: palette.bg || "#202336"
    readonly property color sidebar: palette.sidebar || "#191c2d"
    readonly property color panel: palette.panel || "#292d43"
    readonly property color subtle: palette.subtle || "#343951"
    readonly property color fg: palette.fg || "#f1f3fc"
    readonly property color muted: palette.muted || "#a4abc5"
    readonly property color edge: palette.edge || "#393e56"
    readonly property color accent: palette.accent || "#8daaff"
    readonly property color primary: palette.primary || accent
    readonly property color hero: palette.hero || "#303c60"
    readonly property color danger: palette.danger || "#f18a8a"
    // Text on the primary color: pick whichever of black/white reads better.
    readonly property bool primaryLight: (primary.r * 0.2126 + primary.g * 0.7152 + primary.b * 0.0722) > 0.55
    readonly property color primaryText: primaryLight ? "#111318" : "#ffffff"
    readonly property color success: dark ? "#7fd4a0" : "#1f7a46"
    readonly property color line: Qt.alpha(fg, dark ? 0.08 : 0.10)
    readonly property bool glass: selected.glass === true
    readonly property string background: selected.background || ""
    readonly property string character: selected.character || ""
    readonly property string fontFamily: "Sans Serif"
    readonly property string monoFamily: "monospace"
    // Type scale
    readonly property int textSmall: 12
    readonly property int textBody: 14
    readonly property int textTitle: 17
    readonly property int textPage: 26
    // Spacing scale
    readonly property int gap: 16
    readonly property int pad: 20
    readonly property int radius: selected.radius === undefined ? 12 : selected.radius
    readonly property int radiusSmall: Math.min(radius, 8)
    readonly property bool motion: Backend.state.config ? Backend.state.config.animations !== false : true
}
