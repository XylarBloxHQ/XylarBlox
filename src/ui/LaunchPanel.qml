import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import "."

// Start-up of a Roblox session: steps reported by the engine bridge from its
// real log milestones, automatic repairs, and the redacted engine log.
ColumnLayout {
    id: panel
    required property var app
    property var session: null
    readonly property var s: session || ({})
    readonly property var lines: s.log || []
    readonly property int steps: s.steps || 0
    readonly property int step: s.step || 0
    readonly property bool active: s.active === true
    readonly property bool ready: active && steps > 0 && step >= steps
    readonly property bool failed: !active && !!s.error
    readonly property bool repairing: active && !ready && (s.attempt || 0) > 1
    property bool showLog: true
    spacing: 10

    function title() {
        if (failed)
            return "Roblox stopped";
        if (!active)
            return "Roblox closed";
        return s.label || "Starting Roblox";
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 10
        XIcon {
            name: panel.failed ? "circle-alert" : panel.ready ? "circle-check" : panel.repairing ? "wrench" : "play"
            size: 16
        }
        XLabel {
            objectName: "launchStage"
            text: panel.title()
            color: panel.failed ? Theme.danger : Theme.fg
            font.weight: Font.DemiBold
            elide: Text.ElideRight
            maximumLineCount: 1
            Layout.fillWidth: true
        }
        XLabel {
            visible: panel.active && !panel.ready && panel.steps > 0
            text: "Step " + panel.step + " of " + panel.steps
            font.pixelSize: Theme.textSmall
        }
        XButton {
            visible: panel.active
            text: "Stop Roblox"
            iconName: "x"
            compact: true
            quiet: true
            onClicked: panel.app.confirmStop(panel.s.pid)
        }
        XButton {
            objectName: "launchLogToggle"
            visible: panel.lines.length > 0
            iconOnly: true
            compact: true
            iconName: panel.showLog ? "chevron-down" : "scroll-text"
            text: panel.showLog ? "Hide log" : "Show log"
            onClicked: panel.showLog = !panel.showLog
        }
    }
    XLabel {
        visible: panel.repairing
        text: "Automatic repair: Roblox's crash reporter didn't start inside Darling, so XylarBlox is starting it again (attempt "
              + panel.s.attempt + " of 3)."
        font.pixelSize: Theme.textSmall
        Layout.fillWidth: true
    }
    XProgressBar {
        objectName: "launchProgress"
        Layout.fillWidth: true
        visible: panel.active && !panel.ready
        from: 0
        to: Math.max(1, panel.steps)
        value: panel.step
        indeterminate: panel.steps === 0
    }
    XLabel {
        visible: panel.failed
        text: panel.s.error || ""
        color: Theme.danger
        font.pixelSize: Theme.textSmall
        Layout.fillWidth: true
        maximumLineCount: 4
        elide: Text.ElideRight
    }
    Rectangle {
        visible: panel.showLog && panel.lines.length > 0
        Layout.fillWidth: true
        Layout.preferredHeight: 190
        radius: Theme.radius
        color: Theme.subtle
        border.color: Theme.line
        ListView {
            id: logView
            objectName: "launchLog"
            anchors.fill: parent
            anchors.margins: 10
            anchors.rightMargin: 40
            clip: true
            model: panel.lines
            boundsBehavior: Flickable.StopAtBounds
            ScrollBar.vertical: ScrollBar {}
            onCountChanged: Qt.callLater(positionViewAtEnd)
            delegate: Text {
                required property string modelData
                width: ListView.view.width
                text: modelData
                color: Theme.muted
                font.family: Theme.monoFamily
                font.pixelSize: 11
                elide: Text.ElideRight
                textFormat: Text.PlainText
            }
        }
        XButton {
            anchors.top: parent.top
            anchors.right: parent.right
            anchors.margins: 6
            iconOnly: true
            compact: true
            iconName: "copy"
            text: "Copy log"
            onClicked: Backend.copy(panel.lines.join("\n"))
        }
    }
}
