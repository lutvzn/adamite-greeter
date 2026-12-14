"""Stands in for UPower and NetworkManager in try.sh, with a battery at 87% and a good Wi-Fi signal."""

from gi.repository import Gio, GLib

UPOWER = "org.freedesktop.UPower"
NETWORK = "org.freedesktop.NetworkManager"
NM = "/org/freedesktop/NetworkManager"
WIFI = f"{NM}/Devices/1"
POINT = f"{NM}/AccessPoint/1"

OBJECTS = [
    (
        "/org/freedesktop/UPower/devices/DisplayDevice",
        f"{UPOWER}.Device",
        {"IsPresent": ("b", True), "Percentage": ("d", 87), "State": ("u", 2)},
    ),
    (NM, NETWORK, {"PrimaryConnectionType": ("s", "802-11-wireless"), "Devices": ("ao", [WIFI])}),
    (WIFI, f"{NETWORK}.Device", {"DeviceType": ("u", 2)}),
    (WIFI, f"{NETWORK}.Device.Wireless", {"ActiveAccessPoint": ("o", POINT)}),
    (POINT, f"{NETWORK}.AccessPoint", {"Strength": ("y", 70)}),
]

bus = Gio.bus_get_sync(Gio.BusType.SYSTEM)
for path, interface, values in OBJECTS:
    properties = "".join(f'<property name="{n}" type="{t}" access="read"/>' for n, (t, _) in values.items())
    node = Gio.DBusNodeInfo.new_for_xml(f'<node><interface name="{interface}">{properties}</interface></node>')
    read = lambda *args, values=values: GLib.Variant(*values[args[4]])
    bus.register_object(path, node.interfaces[0], None, read, None)
for name in (UPOWER, NETWORK):
    Gio.bus_own_name_on_connection(bus, name, Gio.BusNameOwnerFlags.NONE, None, None)
GLib.MainLoop().run()
