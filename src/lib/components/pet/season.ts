/** Snow shows on Home in December, January and February. */
export function isWinter(date: Date): boolean {
  const month = date.getMonth();
  return month === 11 || month === 0 || month === 1;
}
