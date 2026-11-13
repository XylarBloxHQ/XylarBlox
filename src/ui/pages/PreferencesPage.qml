import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import ".."

ColumnLayout {
    id: view
    required property var app
    readonly property var themes: app.state.themes || []
    spacing: 18

    XCard {
        Layout.fillWidth: true
        padding: 20
        XLabel {
            text: "Appearance"
            color: Theme.fg
            font.pixelSize: 15
            font.weight: Font.DemiBold
        }
        SettingRow {
            title: "Theme"
            description: "System follows your desktop's light or dark setting."
            ComboBox {
                objectName: "themeChoice"
                model: view.themes
                textRole: "name"
                currentIndex: view.themes.findIndex(function (t) { return t.id === app.cfg.theme; })
                onActivated: app.send("settings", {theme: view.themes[currentIndex].id})
                Layout.preferredWidth: 260
            }
        }
        Divider {}
        SettingRow {
            title: "Show labels in the sidebar"
            description: "Off shows icons only; hover an icon to see its name."
            XSwitch {
                objectName: "navLabels"
                checked: app.cfg.navLabels === true
                onToggled: app.send("settings", {navLabels: checked})
            }
        }
        Divider {}
        SettingRow {
            title: "Animations"
            description: "Fades and hover transitions."
            XSwitch {
                checked: app.cfg.animations !== false
                onToggled: app.send("settings", {animations: checked})
            }
        }
        Divider {}
        SettingRow {
            title: "Quiet while playing"
            description: "XylarBlox checks on Roblox less often while a game is running."
            XSwitch {
                checked: app.cfg.quiet === true
                onToggled: app.send("settings", {quiet: checked})
            }
        }
    }
    XCard {
        Layout.fillWidth: true
        padding: 20
        XLabel {
            text: "XylarBlox updates"
            color: Theme.fg
            font.pixelSize: 15
            font.weight: Font.DemiBold
        }
        SettingRow {
            title: "Release source"
            description: "GitHub repository that publishes XylarBlox. New versions open on GitHub for you to review."
            XField {
                id: releaseRepo
                Layout.preferredWidth: 220
                text: app.cfg.releaseRepo || ""
                placeholderText: "owner/repository"
            }
            XButton {
                objectName: "saveSettings"
                text: "Save"
                compact: true
                enabled: releaseRepo.text !== (app.cfg.releaseRepo || "")
                onClicked: app.send("settings", {releaseRepo: releaseRepo.text})
            }
        }
        RowLayout {
            Layout.fillWidth: true
            spacing: 10
            XLabel {
                Layout.fillWidth: true
                font.pixelSize: Theme.textSmall
                text: app.state.update ? "Installed " + app.state.update.current + ", latest " + app.state.update.latest + ". " + (app.state.update.note || "")
                                       : "You're on XylarBlox " + app.state.version + "."
            }
            XButton {
                text: "Check for updates"
                iconName: "refresh-cw"
                compact: true
                busy: (app.state.busy || []).indexOf("update") >= 0
                onClicked: app.send("checkUpdates")
            }
            XButton {
                visible: !!app.state.update
                text: "View release"
                iconName: "external-link"
                compact: true
                onClicked: app.send("openRelease")
            }
        }
    }
    XCard {
        Layout.fillWidth: true
        padding: 20
        SettingRow {
            title: "Restore previous settings"
            description: "Brings back XylarBlox's settings from the last automatic backup."
            XButton {
                text: "Restore"
                iconName: "rotate-ccw"
                compact: true
                onClicked: app.confirmSettingsRestore()
            }
        }
    }
    XLabel {
        Layout.fillWidth: true
        font.pixelSize: Theme.textSmall
        text: "XylarBlox " + app.state.version + " is an independent project and isn't affiliated with Roblox Corporation."
    }
}
