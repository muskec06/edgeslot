"""What `install.sh --engine-group` sets up for podman.socket (D-129), for
a podman API service started by hand (`podman system service`), which
makes its socket root 0600: group edgeslot-engine, mode 0660. The runtime
gives a plugin that declares the socket (`[needs] engine`) that group."""
import grp
import os
import subprocess

GROUP = "edgeslot-engine"


def group_socket(sock):
    try:
        gid = grp.getgrnam(GROUP).gr_gid
    except KeyError:
        subprocess.run(["groupadd", "-r", GROUP], check=True)
        gid = grp.getgrnam(GROUP).gr_gid
    os.chown(sock, 0, gid)
    os.chmod(sock, 0o660)
