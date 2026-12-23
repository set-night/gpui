import collections
import json
import os
from pathlib import Path
import subprocess
import sys
import threading

import dbus
import dbus.mainloop.glib
import dbus.service
from gi.repository import GLib


DESTINATION = "org.freedesktop.portal.Desktop"
FILE_CHOOSER = "org.freedesktop.portal.FileChooser"
DESKTOP = "/org/freedesktop/portal/desktop"
REQUEST = "org.freedesktop.portal.Request"


class Portal(dbus.service.Object):
    def __init__(self, connection, fixture):
        self.name = dbus.service.BusName(DESTINATION, connection, do_not_queue=True)
        super().__init__(self.name, DESKTOP)
        self.fixture = fixture
        self.calls = []

    @dbus.service.method("org.freedesktop.DBus.Properties", in_signature="ss", out_signature="v")
    def Get(self, interface, name):
        assert (interface, name) == (FILE_CHOOSER, "version")
        return dbus.UInt32(4)

    @dbus.service.method("org.freedesktop.DBus.Properties", in_signature="s", out_signature="a{sv}")
    def GetAll(self, interface):
        return {"version": dbus.UInt32(4)} if interface == FILE_CHOOSER else {}

    @dbus.service.method(FILE_CHOOSER, in_signature="ssa{sv}", out_signature="o", sender_keyword="sender")
    def OpenFile(self, parent, title, options, sender):
        return self.respond("OpenFile", str(options["accept_label"]), parent, title, options, sender)

    @dbus.service.method(FILE_CHOOSER, in_signature="ssa{sv}", out_signature="o", sender_keyword="sender")
    def SaveFile(self, parent, title, options, sender):
        folder = bytes(options["current_folder"]).rstrip(b"\0")
        assert folder == os.fsencode(self.fixture.parent)
        return self.respond("SaveFile", str(options["current_name"]), parent, title, options, sender)

    def respond(self, method, label, parent, title, options, sender):
        assert options["modal"]
        self.calls.append((method, label))
        print(json.dumps(dict(method=method, label=label, parent=parent, title=title)), flush=True)
        sender_component = sender.removeprefix(":").replace(".", "_")
        path = f'{DESKTOP}/request/{sender_component}/{options["handle_token"]}'
        signal = dbus.lowlevel.SignalMessage(path, REQUEST, "Response")
        signal.set_destination(sender)
        signal.append(0, {"uris": [self.fixture.as_uri()]}, signature="ua{sv}")
        self.connection.send_message(signal)
        return dbus.ObjectPath(path)


def main():
    expected, binary = sys.argv[1:]
    assert os.environ["DBUS_SESSION_BUS_ADDRESS"].startswith("unix:")
    dbus.mainloop.glib.DBusGMainLoop(set_as_default=True)
    fixture = Path(os.environ["E7_FIXTURE"])
    assert not fixture.exists()
    connection = dbus.bus.BusConnection(os.environ["DBUS_SESSION_BUS_ADDRESS"])
    portal = Portal(connection, fixture)
    loop = GLib.MainLoop()
    result = []

    def run_requester():
        try:
            proc = subprocess.run([binary], capture_output=True, text=True, timeout=25)
            print(proc.stdout, end="", flush=True)
            print(proc.stderr, end="", file=sys.stderr, flush=True)
            result.append(proc.returncode)
        finally:
            GLib.idle_add(loop.quit)

    thread = threading.Thread(target=run_requester)
    thread.start()
    loop.run()
    thread.join()
    assert result == [0], result
    controls = collections.Counter({("OpenFile", "E7 control"): 1, ("SaveFile", "control.txt"): 1})
    cancelled = collections.Counter({("OpenFile", "E7 close"): 1, ("SaveFile", "close.txt"): 1})
    calls = collections.Counter(portal.calls)
    if expected == "red":
        assert calls == controls + cancelled, calls
    else:
        assert expected == "green"
        assert calls == controls, calls
    assert not fixture.exists()
    print(f"{expected}: Open/Save controls=1/1, requester close Open/Save="
          f'{calls["OpenFile", "E7 close"]}/{calls["SaveFile", "close.txt"]}')


if __name__ == "__main__":
    main()
