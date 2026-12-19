// The text carried by the pairing QR code. Pure, so it is testable.

export interface PairingText {
  lan_ip: string;
  port: number;
  code: string;
}

/** Two labelled lines: readable by any QR scanner, not only by this app. */
export function pairingQrText(info: PairingText): string {
  return `Alamat: ${info.lan_ip}:${info.port}\nKode: ${info.code}`;
}
