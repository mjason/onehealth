// Node-style read operations on a per-evaluation snapshot. No path is ever
// resolved against the server's filesystem.
((files, guides = {}) => {
  const fail = (code, path) => { throw Object.assign(new Error(code + ": " + path), {code, path}); };
  function resolve(path) {
    if (typeof path !== "string") throw new TypeError("需要字符串路径");
    if (!path || path.startsWith("/") || path.includes("\\") || path.includes("\0") || path.includes(":"))
      fail("EACCES", path);
    const parts = path.split("/").filter(x => x && x !== ".");
    if (parts.includes("..")) fail("EACCES", path);
    if (parts[0] === "guides") {
      if (parts.length === 1) return {dir: true, store: guides, file: ""};
      if (parts.length > 2) fail("EACCES", path);
      const file = parts[1];
      if (!Object.hasOwn(guides, file)) fail("ENOENT", path);
      return {dir: false, store: guides, file};
    }
    if (parts[0] === "lib") parts.shift();
    if (parts.length > 1) fail("EACCES", path);
    const file = parts[0] || "";
    if (!file) return {dir: true, store: files, file: ""};
    if (!Object.hasOwn(files, file)) fail("ENOENT", path);
    return {dir: false, store: files, file};
  }
  function bytes(text) {
    const raw = encodeURIComponent(text).replace(/%([0-9A-F]{2})/g, (_, x) => String.fromCharCode(parseInt(x,16)));
    const buf = Uint8Array.from(raw, c => c.charCodeAt(0));
    Object.defineProperty(buf, "toString", {value(encoding="utf8") {
      if (!/^utf-?8$/i.test(encoding)) fail("ERR_UNKNOWN_ENCODING", encoding);
      return decodeURIComponent(Array.from(this, b => "%" + b.toString(16).padStart(2,"0")).join(""));
    }});
    return buf;
  }
  function readFileSync(path, options) {
    const entry = resolve(path);
    if (entry.dir) fail("EISDIR", path);
    const enc = typeof options === "string" ? options : options?.encoding;
    const text = entry.store[entry.file];
    if (enc == null || enc === "buffer") return bytes(text);
    if (!/^utf-?8$/i.test(enc)) fail("ERR_UNKNOWN_ENCODING", enc);
    return text;
  }
  function existsSync(path) {
    try { resolve(path); return true; } catch { return false; }
  }
  const info = isDir => ({isFile:()=>!isDir, isDirectory:()=>isDir, isSymbolicLink:()=>false});
  function statSync(path) {
    const entry = resolve(path);
    return {...info(entry.dir), size: entry.dir ? 0 : bytes(entry.store[entry.file]).length};
  }
  function readdirSync(path, options) {
    const entry = resolve(path);
    if (!entry.dir) fail("ENOTDIR", path);
    const names = Object.keys(entry.store).sort();
    return options?.withFileTypes ? names.map(name=>({name,...info(false)})) : names;
  }
  const api = {readFileSync, existsSync, statSync, readdirSync, promises:{}};
  for (const name of ["readFile","readdir","stat"]) {
    const sync = api[name+"Sync"];
    api.promises[name] = async (...args) => sync(...args);
    api[name] = (...args) => {
      const callback = args.pop();
      if (typeof callback !== "function") throw new TypeError("请传入回调或使用 fs.promises");
      api.promises[name](...args).then(value=>callback(null,value), err=>callback(err));
    };
  }
  Object.freeze(api.promises);
  return Object.freeze(api);
})
