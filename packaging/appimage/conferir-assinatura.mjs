// Confere uma assinatura do `tauri signer` (minisign, com o arquivo e a chave
// pública em base64), sem depender do programa que assinou (REF-089).
//
//   node conferir-assinatura.mjs <chave.pub> <arquivo> <arquivo.sig>
import { createHash, createPublicKey, verify } from "node:crypto";
import { readFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

const text = (value) => Buffer.from(String(value).trim(), "base64").toString();
const bytes = (line) => Buffer.from(line ?? "", "base64");

/** Devolve o comentário assinado, ou lança um erro. */
export function check(publicKey, file, signature) {
  const key = bytes(text(publicKey).split("\n")[1]);
  const [, main, comment = "", global] = text(signature).split("\n");
  const signed = bytes(main);
  if (key.length !== 42 || signed.length !== 74)
    throw new Error("chave ou assinatura fora do formato");
  // Dois bytes do algoritmo, oito do número da chave, e o resto.
  if (!key.subarray(2, 10).equals(signed.subarray(2, 10)))
    throw new Error("assinado com outra chave");
  if (signed.subarray(0, 2).toString() !== "ED")
    throw new Error("algoritmo inesperado");
  const ed25519 = createPublicKey({
    key: Buffer.concat([
      Buffer.from("302a300506032b6570032100", "hex"),
      key.subarray(10),
    ]),
    format: "der",
    type: "spki",
  });
  const digest = createHash("blake2b512").update(file).digest();
  if (!verify(null, digest, ed25519, signed.subarray(10)))
    throw new Error("o arquivo não é o que foi assinado");
  const trusted = comment.replace(/^trusted comment: /, "");
  const whole = Buffer.concat([signed.subarray(10), Buffer.from(trusted)]);
  if (!verify(null, whole, ed25519, bytes(global)))
    throw new Error("o comentário não é o que foi assinado");
  return trusted;
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const [publicKey, file, signature] = process.argv.slice(2);
  try {
    check(
      readFileSync(publicKey, "utf8"),
      readFileSync(file),
      readFileSync(signature, "utf8"),
    );
  } catch (error) {
    console.error(`Assinatura recusada: ${error.message}.`);
    process.exit(1);
  }
}
