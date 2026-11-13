import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "."

// Live state of an install/update. Byte counts come from the actual transfer;
// steps without a trustworthy percentage show an indeterminate bar.
ColumnLayout {
    id: panel
    required property var app
    readonly property var op: app.state.runtimeProgress || ({})
    readonly property bool running: app.operating
    readonly property bool downloading: op.stage === "Downloading"
    readonly property real total: op.total || 0
    readonly property real received: op.received || 0
    spacing: 8
    function mb(n) {
        return (n / 1000000).toFixed(n >= 100000000 ? 0 : 1) + " MB";
    }
    RowLayout {
        Layout.fillWidth: true
        spacing: 10
        XLabel {
            text: panel.downloading ? "Downloading" : (panel.op.stage || "Working")
            color: Theme.fg
            font.weight: Font.DemiBold
        }
        XLabel {
            Layout.fillWidth: true
            text: panel.downloading
                  ? (panel.total > 0 ? panel.mb(panel.received) + " of " + panel.mb(panel.total) : panel.mb(panel.received))
                  : ""
            font.pixelSize: Theme.textSmall
        }
        XLabel {
            visible: panel.downloading && panel.total > 0
            text: Math.floor(100 * panel.received / Math.max(1, panel.total)) + "%"
            color: Theme.fg
            font.pixelSize: Theme.textSmall
        }
        XButton {
            visible: panel.running
            text: "Cancel"
            iconName: "x"
            compact: true
            quiet: true
            onClicked: panel.app.send("runtimeCancel")
        }
    }
    XProgressBar {
        Layout.fillWidth: true
        visible: panel.running
        from: 0
        to: panel.total > 0 ? panel.total : 1
        value: panel.received
        indeterminate: !(panel.downloading && panel.total > 0)
    }
    XLabel {
        visible: text.length > 0 && !panel.downloading
        text: panel.op.detail || ""
        Layout.fillWidth: true
        font.pixelSize: Theme.textSmall
        maximumLineCount: 3
        elide: Text.ElideLeft
        wrapMode: Text.WrapAnywhere
    }
    XLabel {
        visible: panel.downloading && !!panel.op.detail
        text: panel.op.detail || ""
        Layout.fillWidth: true
        font.pixelSize: Theme.textSmall
        elide: Text.ElideRight
        wrapMode: Text.NoWrap
    }
}
