import assert from "node:assert/strict";
import { test } from "node:test";
import { fail } from "./errors.ts";

test("fail names the operation and keeps the error detail", () => {
  assert.equal(fail("Menyimpan pilihan", new Error("akses ditolak")), "Menyimpan pilihan gagal: akses ditolak");
  assert.equal(fail("Memuat katalog", "putus koneksi"), "Memuat katalog gagal: putus koneksi");
});

test("fail handles non-error values without throwing", () => {
  assert.equal(fail("Menyimpan", null), "Menyimpan gagal: null");
  assert.equal(fail("Menyimpan", undefined), "Menyimpan gagal: undefined");
  assert.equal(fail("Menyimpan", { code: 7 }), "Menyimpan gagal: [object Object]");
});
