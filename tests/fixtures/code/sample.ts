// A line comment cites 001:T002.
/*
 * A block comment cites 001:T002.
 */
/** A doc comment cites T002, which only one feature defines. */
export const T002 = { reorder: "001:T002 in a double-quoted string" };

const photo = '📷'; // 📷 001:T002 after characters of two UTF-16 units
const label = `001:T002 ${T002.reorder + "001:T002"} then 001:T002`;
const single = '001:T002';
const pattern = /001:T002/;

export function reorder(T002: string): string {
  return T002 + label + photo + single + pattern.source;
}
