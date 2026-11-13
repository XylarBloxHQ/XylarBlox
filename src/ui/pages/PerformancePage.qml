import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import ".."

ColumnLayout {
    id: view
    required property var app
    readonly property string current: app.cfg.profile || "Balanced"
    property string chosen: current
    onCurrentChanged: chosen = current
    spacing: 18

    function save(profile) {
        app.send("performance", {
                     profile: profile,
                     quality: quality.value,
                     texture: texture.value,
                     msaa: Number(msaa.currentText)
                 });
    }

    RowLayout {
        Layout.fillWidth: true
        spacing: 14
        Repeater {
            model: [
                {n: "Balanced", d: "Roblox's own defaults. Removes everything XylarBlox changed.", i: "shield-check"},
                {n: "Performance", d: "Lower graphics quality and textures, no anti-aliasing. Helps older GPUs.", i: "gauge"},
                {n: "Custom", d: "Pick quality, textures and anti-aliasing yourself.", i: "wrench"}
            ]
            delegate: AbstractButton {
                id: choice
                required property var modelData
                readonly property bool selected: view.chosen === modelData.n
                objectName: "profile-" + modelData.n.toLowerCase()
                Layout.fillWidth: true
                Layout.preferredWidth: 1
                implicitHeight: choiceColumn.implicitHeight + 36
                hoverEnabled: true
                focusPolicy: Qt.StrongFocus
                Accessible.name: modelData.n
                onClicked: {
                    view.chosen = modelData.n;
                    if (modelData.n !== "Custom")
                        view.save(modelData.n);
                }
                background: Rectangle {
                    radius: Theme.radius
                    color: choice.selected ? Qt.alpha(Theme.primary, Theme.dark ? 0.14 : 0.10) : choice.hovered ? Qt.alpha(Theme.subtle, 0.7) : Theme.panel
                    border.width: choice.selected || choice.visualFocus ? 2 : 1
                    border.color: choice.selected || choice.visualFocus ? Theme.primary : Theme.line
                }
                contentItem: Item {
                    ColumnLayout {
                        id: choiceColumn
                        x: 18
                        y: 18
                        width: parent.width - 36
                        spacing: 6
                        RowLayout {
                            spacing: 10
                            XIcon { name: choice.modelData.i; size: 18 }
                            XLabel {
                                text: choice.modelData.n
                                color: Theme.fg
                                font.pixelSize: 15
                                font.weight: Font.DemiBold
                                Layout.fillWidth: true
                            }
                            XIcon {
                                visible: choice.selected
                                name: "circle-check"
                                size: 16
                            }
                        }
                        XLabel {
                            text: choice.modelData.d
                            font.pixelSize: Theme.textSmall
                            Layout.fillWidth: true
                        }
                    }
                }
            }
        }
    }

    XCard {
        visible: view.chosen === "Custom"
        Layout.fillWidth: true
        SettingRow {
            title: "Graphics quality"
            description: "1 is the lowest, 21 the highest. Roblox's in-game slider stops working while this is set."
            Slider {
                id: quality
                from: 1
                to: 21
                stepSize: 1
                snapMode: Slider.SnapAlways
                value: app.cfg.quality || 7
                Layout.preferredWidth: 220
            }
            XLabel {
                text: quality.value
                color: Theme.fg
                Layout.preferredWidth: 24
            }
        }
        Divider {}
        SettingRow {
            title: "Texture quality"
            description: "Lower values use less video memory."
            Segmented {
                id: texture
                property int value: currentIndex
                options: ["Low", "Medium", "High", "Highest"]
                currentIndex: app.cfg.texture === undefined ? 2 : app.cfg.texture
            }
        }
        Divider {}
        SettingRow {
            title: "Anti-aliasing"
            description: "Smooths edges. Off is fastest."
            ComboBox {
                id: msaa
                model: ["0", "1", "2", "4", "8"]
                displayText: currentText === "0" ? "Off" : currentText + "× MSAA"
                currentIndex: Math.max(0, model.indexOf(String(app.cfg.msaa === undefined ? 0 : app.cfg.msaa)))
                Layout.preferredWidth: 140
            }
        }
        RowLayout {
            Layout.fillWidth: true
            Layout.topMargin: 4
            Item { Layout.fillWidth: true }
            XButton {
                objectName: "saveCustom"
                text: "Save"
                iconName: "check"
                primary: true
                onClicked: view.save("Custom")
            }
        }
    }

    XCard {
        Layout.fillWidth: true
        RowLayout {
            Layout.fillWidth: true
            spacing: 16
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 3
                XLabel {
                    text: "Apply to Roblox"
                    color: Theme.fg
                    font.pixelSize: 15
                    font.weight: Font.DemiBold
                }
                XLabel {
                    Layout.fillWidth: true
                    font.pixelSize: Theme.textSmall
                    text: app.state.target
                          ? "Saved: " + view.current + ". XylarBlox backs up Roblox's settings file before the first change."
                          : "Install Roblox first; the settings are written into its folder."
                }
            }
            XButton {
                text: "Restore original"
                iconName: "rotate-ccw"
                quiet: true
                enabled: !!app.state.target
                onClicked: app.confirmRollback()
            }
            XButton {
                objectName: "applyFlags"
                text: "Apply"
                iconName: "check"
                primary: true
                enabled: !!app.state.target
                onClicked: app.confirmApply()
            }
        }
        XLabel {
            Layout.fillWidth: true
            font.pixelSize: Theme.textSmall
            text: "Frame rate is set inside Roblox, under Settings, Maximum Frame Rate. Results depend on your hardware; measure with Benchmarks."
        }
    }
}
