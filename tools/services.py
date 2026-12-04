#!/usr/bin/env python3
"""A stand-in for Microsoft's, Xbox's and Mojang's services, for testing sign-in and online-mode servers
on this Mac with nobody's account. Only test-online/ and demo builds talk to it.

    services.py FOLDER       serve on 127.0.0.1:8099, with its keys in FOLDER
    curl 127.0.0.1:8099/approve     the player typed the code (also: /deny)
    curl '127.0.0.1:8099/fail?what=xsts:2148916238'   (xsts:<XErr>, approved, owned, profile, join, down, none)
    curl '127.0.0.1:8099/life?seconds=60'    how long Minecraft's tokens are good
"""
import base64, hashlib, json, os, secrets, struct, subprocess, sys, time, urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

HERE = sys.argv[1]
NAME, UUID = "WiiUTester", "3f2a6c1e9b7d4e5fa1b2c3d4e5f60718"
S = {"state": "pending", "polls": 0, "fail": "none", "life": 86400, "tokens": set(), "refresh": set(), "joined": {}}


def openssl(*args, data=None):
    return subprocess.run(["openssl", *args], input=data, capture_output=True, check=True).stdout


def key(name, bits="2048"):
    path = os.path.join(HERE, name)
    if not os.path.exists(path):
        openssl("genpkey", "-algorithm", "RSA", "-pkeyopt", "rsa_keygen_bits:" + bits, "-out", path)
    return path


def public(path):
    return openssl("pkey", "-in", path, "-pubout", "-outform", "DER")


SERVICES = key("services.pem", "4096")
PLAYER = key("player.pem")


def pem(title, der):
    b = base64.b64encode(der).decode()
    return f"-----BEGIN {title}-----\n" + "\n".join(b[i:i + 76] for i in range(0, len(b), 76)) + f"\n-----END {title}-----\n"


def iso(t):
    return time.strftime("%Y-%m-%dT%H:%M:%S", time.gmtime(t)) + ".548227Z"


class Handler(BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *a):
        pass

    def answer(self, status, body=None):
        data = b"" if body is None else json.dumps(body).encode()
        print(f"{self.command} {self.path.split('?')[0]} -> {status}", flush=True)
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        self.take("")

    def do_POST(self):
        self.take(self.rfile.read(int(self.headers.get("Content-Length", 0))).decode())

    def take(self, body):
        url = urllib.parse.urlparse(self.path)
        q = dict(urllib.parse.parse_qsl(url.query))
        form = dict(urllib.parse.parse_qsl(body)) if not body.startswith("{") else {}
        j = json.loads(body) if body.startswith("{") else {}
        bearer = self.headers.get("Authorization", "").removeprefix("Bearer ")
        p, host = url.path, "http://127.0.0.1:8099"
        if p in ("/approve", "/deny"):
            S["state"] = p[1:]
            return self.answer(200, {})
        if p == "/fail":
            S["fail"] = q["what"]
            return self.answer(200, {})
        if p == "/life":
            S["life"] = int(q["seconds"])
            return self.answer(200, {})
        if S["fail"] == "down":
            return self.answer(503)
        if p == "/discovery":
            e = lambda **k: {"endpoints": {n: {"uri": host + u} for n, u in k.items()}}
            return self.answer(200, {"environment": "test", "product": "minecraft", "discovery": {
                "product": "minecraft",
                "authentication": e(getPublicKeys="/api.minecraftservices.com/publickeys"),
                "session": e(getProfileById="/sessionserver.mojang.com/session/minecraft/profile/{profileId}",
                             verify="/sessionserver.mojang.com/session/minecraft/hasJoined", join="/sessionserver.mojang.com/session/minecraft/join"),
                "player": e(getAttributes="/attributes", getBlocklist="/blocklist"),
                "profiles": e(getManyByName="/profiles", getByName="/byname/{name}"),
                "telemetry": e(sendEvents="/events")}})
        if p.endswith("/devicecode"):
            assert form["scope"] == "XboxLive.signin offline_access", form
            if form["client_id"] != "test-app":
                return self.answer(400, {"error": "unauthorized_client", "error_description": "AADSTS700016"})
            S["state"], S["polls"] = "pending", 0
            return self.answer(200, {"user_code": "HZN4TEST", "device_code": "the-device-code", "verification_uri": "https://www.microsoft.com/link", "expires_in": 900, "interval": 2, "message": "..."})
        if p.endswith("/token"):
            if form["grant_type"] == "refresh_token":
                if form["refresh_token"] not in S["refresh"]:
                    return self.answer(400, {"error": "invalid_grant"})
            else:
                assert form["device_code"] == "the-device-code"
                S["polls"] += 1
                if S["state"] == "deny":
                    return self.answer(400, {"error": "authorization_declined"})
                if S["state"] != "approve":
                    return self.answer(400, {"error": "slow_down" if S["polls"] == 3 else "authorization_pending"})
            r = "refresh-" + secrets.token_hex(400)
            S["refresh"].add(r)
            return self.answer(200, {"token_type": "Bearer", "expires_in": 3600, "access_token": "ms-" + "x" * 1400, "refresh_token": r})
        if p.endswith("/user/authenticate"):
            assert j["Properties"]["RpsTicket"].startswith("d=ms-") and j["RelyingParty"] == "http://auth.xboxlive.com"
            return self.answer(200, {"Token": "xbl-" + "y" * 1000, "DisplayClaims": {"xui": [{"uhs": "12345"}]}})
        if p.endswith("/xsts/authorize"):
            assert j["Properties"]["UserTokens"][0].startswith("xbl-") and j["RelyingParty"] == "rp://api.minecraftservices.com/"
            if S["fail"].startswith("xsts:"):
                return self.answer(401, {"XErr": int(S["fail"][5:]), "Message": "", "Redirect": ""})
            return self.answer(200, {"Token": "xsts-" + "z" * 1000, "DisplayClaims": {"xui": [{"uhs": "12345"}]}})
        if p.endswith("/login_with_xbox"):
            assert j["identityToken"].startswith("XBL3.0 x=12345;xsts-")
            if S["fail"] == "approved":
                return self.answer(403, {"errorMessage": "Invalid app registration, see https://aka.ms/AppRegInfo for more information"})
            t = "mc-" + secrets.token_hex(500)
            S["tokens"].add(t)
            return self.answer(200, {"username": "x", "roles": [], "access_token": t, "token_type": "Bearer", "expires_in": S["life"]})
        if p.endswith("/publickeys"):
            k = [{"publicKey": base64.b64encode(public(SERVICES)).decode()}]
            return self.answer(200, {"profilePropertyKeys": k, "playerCertificateKeys": k, "authenticationKeys": k})
        if p.endswith("/hasJoined"):
            if S["joined"].get(q["serverId"]) != q["username"]:
                return self.answer(204)
            return self.answer(200, {"id": UUID, "name": NAME, "properties": [], "profileActions": []})
        if "/session/minecraft/profile/" in p:
            return self.answer(200, {"id": UUID, "name": NAME, "properties": [], "profileActions": []})
        if p.endswith("/minecraft/join"):
            if S["fail"] == "join" or j["accessToken"] not in S["tokens"] or j["selectedProfile"] != UUID:
                return self.answer(403, {"error": "ForbiddenOperationException", "errorMessage": "Invalid token"})
            S["joined"][j["serverId"]] = NAME
            return self.answer(204)
        if p.endswith(("/mcstore", "/minecraft/profile", "/player/certificates")) and bearer not in S["tokens"]:
            return self.answer(401, {})
        if p.endswith("/mcstore"):
            return self.answer(200, {"items": [] if S["fail"] == "owned" else [{"name": "product_minecraft", "signature": "s"}, {"name": "game_minecraft", "signature": "s"}], "signature": "s", "keyId": "1"})
        if p.endswith("/minecraft/profile"):
            return self.answer(404, {"error": "NOT_FOUND"}) if S["fail"] == "profile" else self.answer(200, {"id": UUID, "name": NAME, "skins": [], "capes": []})
        if p.endswith("/player/certificates"):
            now = int(time.time())
            until, der = now + 172800, public(PLAYER)
            millis = until * 1000 + 548
            signed = bytes.fromhex(UUID) + struct.pack(">q", millis) + der
            sign = lambda d: base64.b64encode(openssl("dgst", "-sha1", "-sign", SERVICES, data=d)).decode()
            private = openssl("pkcs8", "-topk8", "-nocrypt", "-in", PLAYER, "-outform", "DER")
            return self.answer(200, {"keyPair": {"privateKey": pem("RSA PRIVATE KEY", private), "publicKey": pem("RSA PUBLIC KEY", der)},
                                     "publicKeySignature": sign(b"old"), "publicKeySignatureV2": sign(signed), "expiresAt": iso(until), "refreshedAfter": iso(now + 129600)})
        self.answer(404, {})


ThreadingHTTPServer(("127.0.0.1", 8099), Handler).serve_forever()
