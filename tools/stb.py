"""Run a shell command on the MAG box over SSH: python stb.py "cmd"  (copy: stb.py put LOCAL REMOTE | get REMOTE LOCAL;  run a script from here on the box: stb.py run SCRIPT)"""
import os, subprocess, sys, tempfile

HOST, USER, PW = os.environ.get("KTV_BOX") or sys.exit("set KTV_BOX to the box's address and KTV_PASS to its root password"), "root", os.environ.get("KTV_PASS", "")
# Box runs dropbear 2019: only offers SHA-1 ssh-rsa, so allow it for this host only.
OPTS = ["-o", "HostKeyAlgorithms=+ssh-rsa", "-o", "PubkeyAcceptedAlgorithms=+ssh-rsa",
        "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=/dev/null",
        "-o", "ConnectTimeout=10", "-o", "LogLevel=ERROR"]

askpass = os.path.join(tempfile.gettempdir(), "stb_askpass.cmd" if os.name == "nt" else "stb_askpass.sh")
with open(askpass, "w") as f:  # prints the password from the environment, so it never lies in a file
    f.write("@echo %KTV_PASS%\n" if os.name == "nt" else "#!/bin/sh\nprintf '%s\\n' \"$KTV_PASS\"\n")
os.chmod(askpass, 0o700)
env = dict(os.environ, SSH_ASKPASS=askpass, SSH_ASKPASS_REQUIRE="force", DISPLAY="x")

a = sys.argv[1:]
if a[0] == "put":
    cmd = ["scp", "-O", "-r", *OPTS, a[1], f"{USER}@{HOST}:{a[2]}"]
elif a[0] == "get":
    cmd = ["scp", "-O", "-r", *OPTS, f"{USER}@{HOST}:{a[1]}", a[2]]
elif a[0] == "run":
    cmd = ["ssh", *OPTS, f"{USER}@{HOST}", "sh -s"]
else:
    cmd = ["ssh", *OPTS, f"{USER}@{HOST}", a[0]]
sys.exit(subprocess.run(cmd, env=env, stdin=open(a[1], "rb") if a[0] == "run" else subprocess.DEVNULL).returncode)
