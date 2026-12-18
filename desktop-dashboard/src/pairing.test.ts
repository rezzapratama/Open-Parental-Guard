import assert from "node:assert/strict";
import { test } from "node:test";
import { pairingQrText } from "./pairing.ts";

test("pairingQrText carries the address with port and the code on two lines", () => {
  assert.equal(
    pairingQrText({ lan_ip: "192.168.1.20", port: 47653, code: "K7QP-2M4X" }),
    "Alamat: 192.168.1.20:47653\nKode: K7QP-2M4X",
  );
});
