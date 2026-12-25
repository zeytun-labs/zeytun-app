import { expect, test } from "vitest";
import { addressProblem, isValidListenPort, isValidStunServer, isValidUrl } from "./validation";

test("ports are whole numbers in range", () => {
  for (const good of ["1", "6060", "65535"]) expect(isValidListenPort(good)).toBe(true);
  for (const bad of ["", "0", "65536", "80abc", "-1", "6.5"]) expect(isValidListenPort(bad)).toBe(false);
});

test("web addresses may leave out http, but nothing else gets through", () => {
  for (const good of ["google.com", "http://google.com/", "https://a.example/b?c=1"]) {
    expect(isValidUrl(good)).toBe(true);
  }
  for (const bad of ["", "  ", "ftp://example.com", "file:///etc/passwd", "two words"]) {
    expect(isValidUrl(bad)).toBe(false);
  }
});

test("a server for calls and games needs a port", () => {
  expect(isValidStunServer("stun.voipgate.com:3478")).toBe(true);
  expect(isValidStunServer("stun.voipgate.com")).toBe(false);
  expect(isValidStunServer("stun.voipgate.com:99999")).toBe(false);
});

test("the message fits the kind of address", () => {
  expect(addressProblem("proxyTestUrl", "nope nope")).toContain("https://");
  expect(addressProblem("stunServer", "https://example.com")).toContain(":3478");
  expect(addressProblem("stunServer", "stun.example.com:3478")).toBeNull();
});
