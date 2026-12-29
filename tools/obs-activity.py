"""Optional OBS Studio script. Reports only a recording boolean to local Velor."""
import json
import os
import socket
from pathlib import Path
import obspython as obs

_endpoint = ""
_active = False


def script_description():
    return ("Velor · Live Pill<br>Enable local adapters in Velor first. "
            "For a portable installation, select data/local/ipc.endpoint.")


def script_defaults(settings):
    path = Path(os.environ.get("LOCALAPPDATA", "")) / "Velor/Velor/data/ipc.endpoint"
    obs.obs_data_set_default_string(settings, "endpoint", str(path))


def script_properties():
    props = obs.obs_properties_create()
    obs.obs_properties_add_path(props, "endpoint", "Velor · ipc.endpoint",
                                obs.OBS_PATH_FILE, "Endpoint (*.endpoint)", None)
    return props


def _report(active):
    try:
        if not _endpoint:
            return
        with open(_endpoint, encoding="ascii") as f:
            host, sep, port = f.read(64).strip().partition(":")
        if host != "127.0.0.1" or not sep or not port.isdecimal() or not 0 < int(port) < 65536:
            return
        with socket.create_connection((host, int(port)), timeout=0.05) as connection:
            update = {"Activity": {"Recording": active}}
            connection.sendall((json.dumps(update) + "\n").encode("ascii"))
            connection.recv(256)
    except (OSError, ValueError):
        pass  # Disabled or offline. The host expires an abandoned signal.


def _renew():
    if _active:
        _report(True)


def _recording(on):
    global _active
    if _active == on:
        return
    _active = on
    if on:
        obs.timer_add(_renew, 10000)
    else:
        obs.timer_remove(_renew)
    _report(on)


def _event(event):
    if event == obs.OBS_FRONTEND_EVENT_RECORDING_STARTED:
        _recording(True)
    elif event in (obs.OBS_FRONTEND_EVENT_RECORDING_STOPPED, obs.OBS_FRONTEND_EVENT_EXIT):
        _recording(False)


def script_update(settings):
    global _endpoint
    path = obs.obs_data_get_string(settings, "endpoint")
    if path == _endpoint:
        return
    if _active:
        _report(False)
    _endpoint = path
    if _active:
        _report(True)


def script_load(settings):
    script_update(settings)
    obs.obs_frontend_add_event_callback(_event)
    _recording(obs.obs_frontend_recording_active())


def script_unload():
    obs.obs_frontend_remove_event_callback(_event)
    _recording(False)
