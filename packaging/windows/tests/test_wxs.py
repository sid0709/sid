"""Tests of Sid.wxs itself: the registry layout the package writes, the per-user rules and the
parts that build_msi.py and the app depend on."""
import re
import sys
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import sidwin_common as common  # noqa: E402

NS = "{http://wixtoolset.org/schemas/v4/wxs}"
EXE = "[#SidExe]"
CLIENT = r"Software\Clients\StartMenuInternet\Sid"
CAPABILITIES = CLIENT + r"\Capabilities"
HTML_EXTENSIONS = (".htm", ".html", ".shtml", ".xht", ".xhtml")

# What the app writes at runtime (platform_windows::default_browser::register) and the package must
# write as well: (key, value name or None for the default value, value). {exe} is the full path of
# SID.exe. This table is the contract between the two; change them together.
REGISTRY_LAYOUT = {
    (r"Software\Classes\SidHTML", None, "Sid HTML Document"),
    (r"Software\Classes\SidHTML", "FriendlyTypeName", "Sid HTML Document"),
    (r"Software\Classes\SidHTML", "AppUserModelId", "Sid.Browser"),
    (r"Software\Classes\SidHTML\DefaultIcon", None, '"{exe}",0'),
    (r"Software\Classes\SidHTML\shell\open\command", None, '"{exe}" "%1"'),
    (CLIENT, None, "Sid"),
    (CLIENT + r"\DefaultIcon", None, '"{exe}",0'),
    (CLIENT + r"\shell\open\command", None, '"{exe}"'),
    (CAPABILITIES, "ApplicationName", "Sid"),
    (CAPABILITIES, "ApplicationDescription", "Sid browser"),
    (CAPABILITIES, "ApplicationIcon", "{exe},0"),
    (CAPABILITIES + r"\URLAssociations", "http", "SidHTML"),
    (CAPABILITIES + r"\URLAssociations", "https", "SidHTML"),
    (CAPABILITIES + r"\StartMenu", "StartMenuInternet", "Sid"),
    (r"Software\RegisteredApplications", "Sid", CAPABILITIES),
} | {(CAPABILITIES + r"\FileAssociations", extension, "SidHTML") for extension in HTML_EXTENSIONS} | {
    (rf"Software\Classes\{extension}\OpenWithProgids", "SidHTML", "") for extension in HTML_EXTENSIONS
}


def tree():
    return ET.parse(common.WXS).getroot()


def components():
    return {component.get("Id"): component for component in tree().iter(f"{NS}Component")}


class RegistryTests(unittest.TestCase):
    def test_the_default_browser_component_writes_exactly_the_agreed_layout(self):
        component = components()["DefaultBrowserRegistration"]
        written = set()
        for value in component.findall(f"{NS}RegistryValue"):
            if value.get("KeyPath") == "yes":
                continue  # the package's own marker, under Software\Sid\Installer
            self.assertEqual(value.get("Root"), "HKCU")
            self.assertEqual(value.get("Type"), "string")
            written.add((value.get("Key"), value.get("Name"), value.get("Value", "").replace(EXE, "{exe}")))
        self.assertEqual(written - REGISTRY_LAYOUT, set(), "written by the package but not in the agreed layout")
        self.assertEqual(REGISTRY_LAYOUT - written, set(), "agreed but not written by the package")

    def test_nothing_is_written_outside_the_users_profile(self):
        text = common.WXS.read_text(encoding="utf-8")
        self.assertNotIn('Root="HKLM"', text)
        self.assertNotIn('Root="HKCR"', text)
        for root in re.findall(r'\bRoot="(\w+)"', text):
            self.assertEqual(root, "HKCU")

    def test_the_package_never_sets_the_users_default_apps(self):
        text = common.WXS.read_text(encoding="utf-8")
        self.assertNotIn("UserChoice", text)
        self.assertNotIn("UrlAssociations", text.replace("URLAssociations", ""))


class PerUserRulesTests(unittest.TestCase):
    def test_the_package_is_per_user_with_a_fixed_upgrade_code(self):
        package = tree().find(f"{NS}Package")
        self.assertEqual(package.get("Scope"), "perUser")
        self.assertEqual(package.get("Version"), "$(ProductVersion)")
        self.assertEqual(package.get("ProductCode"), "$(ProductCode)")
        self.assertRegex(package.get("UpgradeCode"), r"^[0-9A-F]{8}(-[0-9A-F]{4}){3}-[0-9A-F]{12}$")
        self.assertIsNotNone(package.find(f"{NS}MajorUpgrade"))

    def test_every_component_has_a_registry_value_as_its_key_path_and_no_two_are_alike(self):
        seen = set()
        for name, component in components().items():
            key_paths = [value for value in component.findall(f"{NS}RegistryValue") if value.get("KeyPath") == "yes"]
            self.assertEqual(len(key_paths), 1, name)
            self.assertEqual(key_paths[0].get("Root"), "HKCU", name)
            identity = (key_paths[0].get("Key"), key_paths[0].get("Name"))
            self.assertNotIn(identity, seen, name)
            seen.add(identity)

    def test_the_shortcut_is_not_advertised_and_carries_the_app_user_model_id(self):
        component = components()["StartMenuShortcut"]
        self.assertEqual(component.get("Directory"), "ProgramMenuFolder")
        shortcut = component.find(f"{NS}Shortcut")
        self.assertEqual(shortcut.get("Target"), EXE)
        self.assertNotEqual(shortcut.get("Advertise"), "yes")
        self.assertEqual(shortcut.get("Name"), "Sid")
        self.assertEqual(shortcut.get("WorkingDirectory"), "InstallFolder")
        prop = shortcut.find(f"{NS}ShortcutProperty")
        self.assertEqual((prop.get("Key"), prop.get("Value")), ("System.AppUserModel.ID", "Sid.Browser"))

    def test_the_install_folder_is_under_local_app_data_programs(self):
        standard = [d for d in tree().iter(f"{NS}StandardDirectory") if d.get("Id") == "LocalAppDataFolder"][0]
        programs = standard.find(f"{NS}Directory")
        self.assertEqual(programs.get("Name"), "Programs")
        self.assertEqual(programs.find(f"{NS}Directory").get("Id"), "InstallFolder")
        self.assertEqual(programs.find(f"{NS}Directory").get("Name"), "Sid")

    def test_uninstall_removes_the_folder_but_only_one_called_programs_sid(self):
        text = common.WXS.read_text(encoding="utf-8")
        self.assertIn("RemoveFolderEx", text)
        self.assertIn(r'\Programs\Sid"', text)
        self.assertNotIn("%LOCALAPPDATA%\\SID\"", text)
        removed = [element.get("Directory") for element in tree().iter(f"{NS}RemoveFolder")]
        self.assertEqual(sorted(removed), ["InstallFolder", "SidProgramsFolder"])

    def test_repair_and_modify_are_hidden_because_the_app_updates_itself(self):
        properties = {p.get("Id"): p.get("Value") for p in tree().iter(f"{NS}Property")}
        self.assertEqual(properties["ARPNOREPAIR"], "1")
        self.assertEqual(properties["ARPNOMODIFY"], "1")
        self.assertEqual(properties["ARPPRODUCTICON"], "SidIcon.ico")

    def test_old_windows_is_refused(self):
        launch = tree().find(f".//{NS}Launch")
        self.assertIn("VersionNT >= 1000", launch.get("Condition"))
        self.assertIn("WindowsBuild >= 17763", launch.get("Condition"))
        self.assertTrue(launch.get("Condition").startswith("Installed OR"))

    def test_a_running_sid_is_asked_to_close(self):
        util = "{http://wixtoolset.org/schemas/v4/wxs/util}"
        close = tree().find(f".//{util}CloseApplication")
        self.assertEqual(close.get("Target"), "SID.exe")
        self.assertEqual(close.get("RebootPrompt"), "no")

    def test_the_xml_comments_are_legal(self):
        # XML forbids a double hyphen inside a comment; ElementTree would not notice a lone one.
        for comment in re.findall(r"<!--(.*?)-->", common.WXS.read_text(encoding="utf-8"), re.DOTALL):
            self.assertNotIn("--", comment)

    def test_each_name_given_on_the_command_line_is_used(self):
        text = common.WXS.read_text(encoding="utf-8")
        for name in ("ProductVersion", "FullVersion", "ProductCode", "IconFile"):
            self.assertIn(f"$({name})", text)


if __name__ == "__main__":
    unittest.main()
