"use strict";

const $ = selector => document.querySelector(selector);
const native = window.__TAURI__;
const preview = !native && location.search === "?preview" &&
  (location.protocol === "file:" || ["localhost", "127.0.0.1"].includes(location.hostname));
const legacyKey = "shefu.accounts.v1";
const APP_VERSION = "2.0.0";
const windowApi = native?.window.getCurrentWindow();
const icons = {
  help: '<circle cx="12" cy="12" r="9"/><path d="M9.5 9a2.6 2.6 0 1 1 4.2 2c-1 .7-1.7 1-1.7 2.4M12 17h.01"/>',
  minus: '<path d="M4 12h16"/>',
  square: '<rect x="5" y="5" width="14" height="14" rx="1.5"/>',
  close: '<path d="m5 5 14 14M19 5 5 19"/>',
  search: '<circle cx="10.5" cy="10.5" r="7"/><path d="m16 16 5 5"/>',
  check: '<path d="m4 12 5 5L20 6"/>',
  plus: '<path d="M5 12h14M12 5v14"/>',
  copy: '<rect x="8" y="8" width="12" height="13" rx="2"/><path d="M15 5V4a1 1 0 0 0-1-1H5a2 2 0 0 0-2 2v10a1 1 0 0 0 1 1h1"/>',
  trash: '<path d="M3 6h18M9 6V3h6v3M5 6l1 13a2 2 0 0 0 2 2h8a2 2 0 0 0 2-2l1-13M10 10v7m4-7v7"/>',
  level: '<path d="m12 3 10 5-10 5L2 8Zm-10 9 10 5 10-5M2 16l10 5 10-5"/>',
  trophy: '<path d="M7 3h10v6a5 5 0 1 1-10 0ZM7 5H3v2a5 5 0 0 0 5 5m9-7h4v2a5 5 0 0 1-5 5m-4 2v6m-4 1h8"/>',
  shield: '<path d="m12 2 8 3v6q0 7-8 11-8-4-8-11V5Zm-4 9 3 3 5-5"/>',
  time: '<circle cx="12" cy="12" r="9"/><path d="M12 7v5l3 2"/>',
  key: '<path d="M9 12a6 6 0 1 1 4 4L8 21H3v-5Zm7-5 1 1"/>',
  refresh: '<path d="M21 12a9 9 0 1 1-2.6-6.3M21 3v6h-6"/>',
  stop: '<rect x="6" y="6" width="12" height="12" rx="2"/>',
  gear: '<circle cx="12" cy="12" r="3"/><path d="M12 2v3m0 14v3M2 12h3m14 0h3M4.9 4.9l2.1 2.1m10 10 2.1 2.1M19.1 4.9 17 7m-10 10-2.1 2.1"/>',
  logout: '<path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4m7 14 5-5-5-5m5 5H9"/>',
  eraser: '<path d="m7 21-4.3-4.3c-1-1-1-2.5 0-3.4l9.6-9.6c1-1 2.5-1 3.4 0l5.6 5.6c1 1 1 2.5 0 3.4L13 21m-6 0h15M5 11l9 9"/>',
  box: '<path d="M11 21.7a2 2 0 0 0 2 0l7-4A2 2 0 0 0 21 16V8a2 2 0 0 0-1-1.7l-7-4a2 2 0 0 0-2 0l-7 4A2 2 0 0 0 3 8v8a2 2 0 0 0 1 1.7ZM12 22V12m-8.7-5 7.7 4.7a2 2 0 0 0 2 0L20.7 7"/>',
  alert: '<path d="m21.7 18-8-14a2 2 0 0 0-3.4 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.7-3M12 9v4m0 4h.01"/>',
  steam: '<path stroke="none" fill="currentColor" fill-rule="evenodd" d="M.5 11A11.5 11.5 0 1 1 1 15.4l4.5 1.9a3.3 3.3 0 0 0 6.4-.1l4.6-3.3a4.6 4.6 0 1 0-5.6-4.6v.5L8 13.6a3.3 3.3 0 0 0-1.7.6Zm15-4.7a3 3 0 1 0 0 6 3 3 0 1 0 0-6Zm0 .8a2.2 2.2 0 1 0 0 4.4 2.2 2.2 0 1 0 0-4.4ZM7.1 15a2.4 2.4 0 1 1-.7 3l1.8.7a1.8 1.8 0 1 0 1.4-3.3l-1.7-.7Z"/>'
};

const list = $("#list");
const query = $("#query");
const detail = $("#detail");
const addDialog = $("#addDialog");
const removeDialog = $("#removeDialog");
const confirmDialog = $("#confirmDialog");
const settingsDialog = $("#settingsDialog");
const items = $("#items");
const rows = new Map();
const compact = matchMedia("(max-width: 519px)");
const launch = $("#launch");
const toast = $("#toast");
const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)");

const PUBLIC_TTL = 1800;
const DEEP_TTL = 21600;
const AUTO_CAP = 10;
const FAIL_LIMIT = 3;
const DEEP_GAP = 1200;
const PUBLIC_GAP = 300;
const PUBLIC_WORKERS = 2;
const FOREVER = 2000000000;
const PREMIER_BOUNDS = [5000, 10000, 15000, 20000, 25000, 30000];
const TIER_COLOR = ["#c3cbd9", "#8fd0ff", "#6f96ff", "#be86ff", "#ee7bf6", "#ff6464", "#ffd257"];
const WINGMAN_NAMES = {
  1: "Silver I", 2: "Silver II", 3: "Silver III", 4: "Silver IV", 5: "Silver Elite", 6: "Silver Elite Master",
  7: "Gold Nova I", 8: "Gold Nova II", 9: "Gold Nova III", 10: "Gold Nova Master",
  11: "Master Guardian I", 12: "Master Guardian II", 13: "Master Guardian Elite", 14: "Distinguished Master Guardian",
  15: "Legendary Eagle", 16: "Legendary Eagle Master", 17: "Supreme Master First Class", 18: "The Global Elite"
};
const STATE_LABEL = {
  valid: "Token valid", invalid: "Token invalid", checking: "Checking…",
  queued: "In queue", unknown: "Can't check", unchecked: "Not checked"
};

let entries = [];
let reports = {};
let legacy = [];
let accounts = [];
let activeLogin = null;
let elevated = true;
let keyed = false;
let selected;
let visible = [];
let rowHeight;
let pendingRemoval;
let readable = true;
let sweep = null;
let publicLeft = 0;
let paused = false;
let timer;
const probing = {};
const warrantyTried = new Set();

const nowSec = () => Math.floor(Date.now() / 1000);
const sleep = ms => new Promise(resolve => setTimeout(resolve, ms));
const reportOf = account => reports[account.sid] ?? {};
const bySid = sid => accounts.find(a => a.sid === sid);
const isActive = account => !!activeLogin && !!account.login && activeLogin.toLowerCase() === account.login.toLowerCase();

function element(tag, text, className) {
  const node = document.createElement(tag);
  if (text) node.textContent = text;
  if (className) node.className = className;
  return node;
}

function icon(name) {
  const template = element("template");
  template.innerHTML = '<svg viewBox="0 0 24 24" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">' + icons[name] + '</svg>';
  return template.content.firstChild;
}

function hydrate(root) {
  root.querySelectorAll("[data-icon]").forEach(node => node.replaceChildren(icon(node.dataset.icon)));
}

function notify(text) {
  clearTimeout(timer);
  toast.textContent = text;
  toast.classList.add("visible");
  timer = setTimeout(() => toast.classList.remove("visible"), 3800);
}

function mockInvoke(command, args = {}) {
  const now = nowSec();
  if (!mockInvoke.db) {
    const seeded = (window.exampleAccounts ?? []).map((sample, i) => {
      const valid = sample.state !== "Token invalid";
      const entry = {
        login: sample.name, sid: sample.id, added: now - i * 3600,
        expires: valid ? now + 5000000 : now - 100,
        warranty: sample.warranty === "Ended" ? now - 100 : now + 19242, noWarranty: false
      };
      const report = {
        sid: sample.id, verdict: valid ? "live" : "dead", persona: sample.name,
        avatar: sample.photo ? "../preview/" + sample.photo + ".png" : null,
        presence: 1, premier: Number(sample.rating) || null, wins: valid ? 42 : null,
        wingman: valid ? 11 : null, level: Number(sample.level) || null,
        vac: false, vacCount: 0, gameBans: 0, profileAt: now - 60, deepAt: now - 60
      };
      return { entry, report };
    });
    mockInvoke.db = {
      entries: seeded.map(s => s.entry),
      reports: Object.fromEntries(seeded.map(s => [s.report.sid, s.report])),
      active: null, keyed: false
    };
  }
  const db = mockInvoke.db;
  const find = sid => db.entries.find(e => e.sid === sid);
  return new Promise((resolve, reject) => {
    setTimeout(() => {
      switch (command) {
        case "roster": return resolve({ entries: db.entries.map(e => ({ ...e })), reports: Object.values(db.reports).map(r => ({ ...r })), active: db.active, elevated: true, keyed: db.keyed });
        case "enroll": {
          const [login, token] = String(args.line ?? "").split("----");
          if (!login || !token) return reject("Paste the account as username----token.");
          const sid = "7656119" + String(Math.floor(Math.random() * 1e10)).padStart(10, "0");
          const entry = { login: login.trim(), sid, added: now, expires: now + 5000000, warranty: null, noWarranty: false };
          db.entries.push(entry);
          return resolve(entry);
        }
        case "dismiss": db.entries = db.entries.filter(e => e.sid !== args.sid); delete db.reports[args.sid]; return resolve();
        case "purge": db.entries = []; db.reports = {}; return resolve();
        case "export_line": { const e = find(args.sid); return e ? resolve(e.login + "----eyJ0eXAiOiJKV1QiLCJhbGciOiJFZERTQSJ9.preview") : reject("That account is no longer in the list."); }
        case "save_key": db.keyed = !!String(args.key ?? "").trim(); return resolve(db.keyed);
        case "sign_in": { const e = find(args.sid); if (!e) return reject("That account is no longer in the list."); db.active = e.login; return resolve("Signed in as " + e.login + ". Steam is starting."); }
        case "sign_out": db.active = null; return resolve("Signed out. Steam will ask which account to use.");
        case "wipe_steam": db.active = null; return resolve("Steam data cleared on this PC.");
        case "active_login": return resolve(db.active);
        case "elevate": return resolve();
        case "probe_public": {
          const report = db.reports[args.sid] ?? { sid: args.sid };
          report.profileAt = now;
          db.reports[args.sid] = report;
          return resolve(report);
        }
        case "probe_deep": {
          const report = db.reports[args.sid] ?? { sid: args.sid };
          const entry = find(args.sid);
          const live = entry && entry.expires > now;
          report.verdict = live ? "live" : "dead";
          if (live) {
            report.premier = report.premier ?? 3000 + Math.floor(Math.random() * 28000);
            report.wins = report.wins ?? Math.floor(Math.random() * 120);
            report.wingman = report.wingman ?? 1 + Math.floor(Math.random() * 18);
          }
          report.deepAt = now;
          db.reports[args.sid] = report;
          return resolve(report);
        }
        case "probe_inventory": return Math.random() > 0.25 ? resolve(Math.round(Math.random() * 40000) / 100) : reject("Can't check the inventory right now. It may be private, or try again later.");
        case "warranty": { const e = find(args.sid); if (e && e.warranty == null) e.warranty = now + 10800; return resolve(e ? { ends: e.warranty, none: e.noWarranty } : null); }
        case "release_info": return resolve(null);
        case "open_link": return resolve();
        case "open_steam": return resolve();
        default: return resolve();
      }
    }, command === "probe_deep" ? 650 : command === "probe_public" ? 220 : command === "probe_inventory" ? 900 : 90);
  });
}

const call = native ? native.core.invoke : mockInvoke;

function readLegacy() {
  const saved = JSON.parse(localStorage.getItem(legacyKey) ?? "[]");
  if (!Array.isArray(saved)) throw new Error();
  const ids = new Set();
  const names = new Map();
  return saved.map(({name, id, level, rating, prime}) => {
    if (![name, id, level, rating].every(v => typeof v === "string") ||
        typeof prime !== "boolean" || !/^[\p{L}\p{M}\p{N} ._'()-]{1,40}$/u.test(name) ||
        !name.trim() || name.includes("----") || (id && !/^\d{17}$/.test(id)) ||
        !/^\d{0,5}$/.test(level) || !/^\d{0,5}$/.test(rating)) throw new Error();
    const key = name.toLowerCase();
    if ((id && ids.has(id)) || (names.has(key) && (!id || !names.get(key)))) throw new Error();
    names.set(key, id);
    if (id) ids.add(id);
    return {name, id, level, rating, prime};
  });
}

function saveLegacy() {
  localStorage.setItem(legacyKey, JSON.stringify(legacy));
}

function rebuild() {
  const keep = selected?.key;
  const taken = new Set(entries.map(e => e.sid));
  accounts = entries.map(e => ({
    key: e.sid, sid: e.sid, login: e.login, token: true,
    name: reports[e.sid]?.persona || e.login,
    added: e.added, expires: e.expires, warranty: e.warranty, noWarranty: e.noWarranty
  }));
  for (const row of legacy) {
    if (row.id && taken.has(row.id)) continue;
    accounts.push({ key: "legacy:" + (row.id || row.name), sid: row.id || "", name: row.name, token: false, legacy: row });
  }
  selected = accounts.find(a => a.key === keep);
}

function tokenState(account) {
  if (!account.token) return "unchecked";
  if (account.expires && nowSec() >= account.expires) return "invalid";
  const report = reportOf(account);
  if (probing[account.sid] === "checking") return "checking";
  if (report.verdict === "live") return "valid";
  if (report.verdict === "dead") return "invalid";
  if (probing[account.sid] === "queued") return "queued";
  if (report.verdict === "unclear") return "unknown";
  return "unchecked";
}

function paintAvatar(target, account, big) {
  const report = reportOf(account);
  const photo = account.token ? report.avatar : null;
  const existing = target.querySelector("img");
  if (!photo || existing?.getAttribute("src") !== photo) {
    if (existing) existing.remove();
    target.querySelector(".initial")?.remove();
    if (photo) {
      const img = element("img");
      img.alt = "";
      img.onload = () => img.classList.add("loaded");
      img.onerror = () => { img.remove(); target.prepend(element("span", Array.from(account.name)[0].toUpperCase(), "initial")); };
      img.src = photo;
      target.prepend(img);
    } else {
      target.prepend(element("span", Array.from(account.name)[0].toUpperCase(), "initial"));
    }
  }
  if (big) {
    const dot = target.querySelector(".presence");
    if (!dot) return;
    const hidden = !account.token || report.profileAt == null;
    dot.hidden = hidden;
    if (hidden) return;
    const cls = report.hiddenProfile ? "private" : report.presence === 6 ? "ingame" : report.presence === 1 ? "online" : "";
    dot.className = "presence" + (cls ? " " + cls : "");
    dot.title = report.hiddenProfile ? "Private profile" : report.presence === 6 ? (report.game || "In game") : report.presence === 1 ? "Online" : "Offline";
  }
}

function selectAccount(account) {
  rows.get(selected)?.querySelector(".row").setAttribute("aria-pressed", "false");
  rows.get(account)?.querySelector(".row").setAttribute("aria-pressed", "true");
  $(".profile").classList.toggle("alternate", accounts.indexOf(account) % 2 === 1);
  if (account && selected === account) return;
  selected = account;
  $(".scroll").scrollTop = 0;
  renderDetail(true);
  paintFooter();
}

function createRow(account, index) {
  const item = $("#row").content.firstElementChild.cloneNode(true);
  const row = item.querySelector(".row");
  paintAvatar(row.querySelector(".avatar"), account, false);
  row.querySelector("strong").textContent = account.name;
  const sub = row.querySelector("small");
  sub.textContent = account.sid;
  sub.hidden = !account.sid;
  row.dataset.index = index;
  row.setAttribute("aria-pressed", account === selected);
  row.onclick = () => selectAccount(account);
  const discard = item.querySelector(".discard");
  discard.setAttribute("aria-label", "Delete " + account.name);
  discard.onclick = () => confirmRemoval(account);
  paintRow(account, item);
  return item;
}

function paintRow(account, item = rows.get(account)) {
  if (!item) return;
  const row = item.querySelector(".row");
  const state = tokenState(account);
  const indicator = row.querySelector(".indicator");
  indicator.classList.toggle("valid", state === "valid");
  indicator.classList.toggle("invalid", state === "invalid");
  indicator.classList.toggle("checking", state === "checking" || state === "queued");
  indicator.classList.toggle("unknown", state === "unknown");
  indicator.setAttribute("aria-hidden", "true");
  const status = STATE_LABEL[state];
  row.title = account.name + " · " + status;
  row.setAttribute("aria-label", [account.name, account.sid, status].filter(Boolean).join(", "));
  row.querySelector("strong").textContent = account.name;
  paintAvatar(row.querySelector(".avatar"), account, false);
}

function renderRows() {
  if (!visible.length) return;
  const start = rowHeight ? Math.max(0, Math.floor(list.scrollTop / rowHeight) - 6) : 0;
  const end = rowHeight
    ? Math.min(visible.length, Math.ceil((list.scrollTop + list.clientHeight) / rowHeight) + 6)
    : visible.length;
  const needed = new Set(visible.slice(start, end));
  for (const [account, item] of rows) {
    if (!needed.has(account)) {
      item.remove();
      rows.delete(account);
    }
  }
  items.style.paddingBlock = (start * rowHeight) + "px " + ((visible.length - end) * rowHeight) + "px";
  let cursor = items.firstElementChild;
  for (let i = start; i < end; i++) {
    const account = visible[i];
    if (!rows.has(account)) rows.set(account, createRow(account, i));
    const item = rows.get(account);
    if (cursor !== item) items.insertBefore(item, cursor);
    cursor = item.nextElementSibling;
  }
}

function reveal(index, focus = false) {
  if (index < 0 || index >= visible.length) return;
  if (rowHeight) {
    const top = index * rowHeight;
    if (top < list.scrollTop) list.scrollTop = top;
    else if (top + rowHeight > list.scrollTop + list.clientHeight)
      list.scrollTop = top + rowHeight - list.clientHeight;
    renderRows();
  }
  const row = rows.get(visible[index])?.querySelector(".row");
  if (!row) return;
  if (focus) row.focus({preventScroll:true});
  if (!rowHeight) row.scrollIntoView({block:"nearest", inline:"nearest"});
}

function renderList(preferredKey = selected?.key) {
  const term = query.value.toLowerCase().trim();
  visible = accounts.filter(a => a.name.toLowerCase().includes(term) || (a.sid && a.sid.includes(term)));
  $("#count").textContent = visible.length;
  $("#count").title = visible.length + " of " + accounts.length + " accounts";
  $("#deleteAll").hidden = !accounts.length;
  $("#recheck").hidden = !entries.length;
  rows.clear();
  items.replaceChildren();
  list.scrollTop = 0;
  items.style.paddingBlock = "0";
  if (!visible.length && accounts.length) items.append(element("p", "No matching accounts", "empty"));
  renderRows();
  const preferred = visible.find(a => a.key === preferredKey);
  selectAccount(preferred ?? visible[0]);
  reveal(visible.indexOf(selected));
}

function resizeList() {
  const height = compact.matches ? 0 : parseInt(getComputedStyle(list).getPropertyValue("--row-height"), 10);
  const first = rowHeight ? list.scrollTop / rowHeight : 0;
  const atEnd = list.scrollTop > 0 && list.scrollTop + list.clientHeight >= list.scrollHeight - 1;
  rowHeight = height;
  renderRows();
  if (height) list.scrollTop = atEnd ? list.scrollHeight : first * height;
  renderRows();
}

function premierTier(rating) {
  return PREMIER_BOUNDS.reduce((tier, bound) => tier + (rating >= bound ? 1 : 0), 0);
}

function fmtLeft(seconds) {
  if (seconds < 3600) return Math.max(1, Math.round(seconds / 60)) + "m";
  if (seconds < 86400) return Math.floor(seconds / 3600) + "h " + Math.floor((seconds % 3600) / 60) + "m";
  return Math.floor(seconds / 86400) + "d " + Math.floor((seconds % 86400) / 3600) + "h";
}

function fmtCountdown(seconds) {
  const pad = n => String(n).padStart(2, "0");
  const days = Math.floor(seconds / 86400);
  const clock = pad(Math.floor((seconds % 86400) / 3600)) + ":" + pad(Math.floor((seconds % 3600) / 60)) + ":" + pad(seconds % 60);
  return days > 0 ? days + "d " + clock : clock;
}

function warrantyText(account) {
  if (!account.token) return "—";
  if (account.noWarranty) return "No warranty";
  if (account.warranty == null) return warrantyTried.has(account.sid) ? "No warranty info" : "Loading…";
  const left = account.warranty - nowSec();
  return left > 0 ? fmtCountdown(left) : "Ended";
}

function cooldownText(report) {
  const ends = report.cooldown;
  if (!ends || ends <= nowSec()) return "None";
  if (ends >= FOREVER) return "Permanent";
  return "Active · " + fmtLeft(ends - nowSec()) + " left";
}

function renderDetail(animate = false) {
  const account = selected;
  const previous = detail.lastElementChild;
  if (!account) {
    detail.replaceChildren();
    const message = element("div", "", "empty");
    if (accounts.length) message.append(element("h2", "No results"), "Try another name or Steam ID.");
    else message.append(element("h2", "No accounts yet"), "Add one with username----token, or open Steam to sign in.");
    detail.append(message);
    return;
  }

  const report = reportOf(account);
  const state = tokenState(account);
  const card = $("#account").content.cloneNode(true);
  paintAvatar(card.querySelector(".avatar"), account, true);
  card.querySelector("h2").textContent = account.name;
  card.querySelector(".active").hidden = !isActive(account);
  const prime = card.querySelector(".prime");
  const hasPrime = account.token ? report.premier > 0 : !!account.legacy?.prime;
  prime.hidden = !hasPrime;
  if (hasPrime) {
    const badge = element("img");
    badge.src = "assets/prime.png";
    badge.alt = "";
    prime.prepend(badge);
  }
  const id = card.querySelector(".identifier");
  id.querySelector("span").textContent = account.sid || "No Steam ID saved";
  const copy = id.querySelector("button");
  copy.hidden = !account.sid;
  copy.onclick = async () => {
    try {
      await navigator.clipboard.writeText(account.sid);
      copy.replaceChildren(icon("check"));
      setTimeout(() => copy.replaceChildren(icon("copy")), 1500);
      notify("Steam ID copied");
    } catch {
      notify("Copy unavailable. Select the ID and copy it manually.");
    }
  };

  const details = card.querySelector("dl");
  function stat(symbol, label, value, style) {
    const line = element("div");
    const key = element("dt", label);
    key.prepend(icon(symbol));
    const val = element("dd", "", style);
    if (typeof value === "string") val.textContent = value;
    else val.append(...value);
    line.append(key, val);
    details.append(line);
    return val;
  }

  if (account.token) {
    const rating = report.premier;
    if (rating > 0) {
      const tier = premierTier(rating);
      const badge = element("img", "", "rankBadge");
      badge.src = "assets/premier/" + tier + ".png";
      badge.alt = "";
      const number = element("span", rating.toLocaleString("en-US"), "ratingNumber");
      number.style.color = TIER_COLOR[tier];
      const pieces = [badge, number];
      if (report.wins > 0) pieces.push(element("small", report.wins + " wins", "wins"));
      stat("trophy", "Premier rating", pieces, "rating");
    } else {
      stat("trophy", "Premier rating", state === "checking" || state === "queued" ? "Checking…" : "None", "muted");
    }
    const wingman = report.wingman;
    if (wingman >= 1 && wingman <= 18) {
      const badge = element("img", "", "rankBadge");
      badge.src = "assets/wingman/" + wingman + ".png";
      badge.alt = "";
      stat("shield", "Wingman", [badge, element("span", WINGMAN_NAMES[wingman])]);
    } else {
      stat("shield", "Wingman", "None", "muted");
    }
    stat("level", "Steam level", report.level != null ? String(report.level) : keyed ? "Not checked" : "Needs API key", report.level != null ? "" : "muted");
    stat("shield", "VAC status", report.vac === true ? "Banned" : report.vac === false ? "Clean" : keyed ? "Not checked" : "Needs API key",
      report.vac === true ? "bad" : report.vac === false ? "good" : "muted");
    const cooldown = cooldownText(report);
    stat("time", "Cooldown", cooldown, cooldown === "None" ? "muted" : report.cooldown >= FOREVER ? "bad" : "warn").id = "cooldownVal";
    stat("key", "Login token", STATE_LABEL[state], state === "valid" ? "good" : state === "invalid" ? "bad" : "muted");
    stat("time", "Warranty", warrantyText(account), account.warranty > nowSec() ? "good" : "").id = "warrantyVal";
    stat("box", "Inventory", report.invValue != null ? "$" + report.invValue.toFixed(2) : "Not checked", report.invValue != null ? "" : "muted").id = "invVal";
  } else {
    const saved = account.legacy;
    stat("trophy", "Premier rating", saved.rating ? Number(saved.rating).toLocaleString("en-US") : "—");
    stat("level", "Steam level", saved.level || "—");
    stat("key", "Login token", "Not saved", "muted");
    stat("time", "Warranty", "—", "muted");
  }

  const tools = card.querySelector(".tools");
  if (account.token) {
    const recheck = element("button", "Check again", "secondary small");
    recheck.prepend(icon("refresh"));
    recheck.onclick = () => manualCheck(account, recheck);
    const exportLine = element("button", "Copy login", "secondary small");
    exportLine.prepend(icon("key"));
    exportLine.onclick = async () => {
      try {
        const line = await call("export_line", { sid: account.sid });
        await navigator.clipboard.writeText(line);
        notify("Login line copied. Keep it private.");
      } catch (error) {
        notify(String(error));
      }
    };
    const inventory = element("button", "Inventory", "secondary small");
    inventory.prepend(icon("box"));
    inventory.onclick = () => checkInventory(account, inventory);
    tools.append(recheck, exportLine, inventory);
  } else {
    tools.append(element("p", "Saved before tokens. Add this account again with username----token to check it and log in from here.", "fine"));
  }

  const current = element("div", "", "entry");
  current.append(card);
  detail.replaceChildren(current);
  if (animate && previous?.classList.contains("entry") && !reducedMotion.matches) {
    previous.inert = true;
    previous.classList.add("leaving");
    detail.prepend(previous);
    const exit = previous.animate([{opacity:1}, {opacity:0, transform:"translateY(-3px)"}], 140);
    exit.finished.finally(() => previous.remove());
  }
}

function repaint(account) {
  if (!account) return;
  if (account.token) account.name = reportOf(account).persona || account.login;
  paintRow(account);
  if (account === selected) {
    renderDetail(false);
    paintFooter();
  }
}

function paintFooter() {
  const label = launch.lastElementChild;
  if (selected?.token) {
    label.textContent = isActive(selected) ? "Re-login" : "Log in";
    $("#hint").textContent = "Signs Steam in as " + selected.name + " on this PC. Steam restarts during the switch.";
  } else if (selected) {
    label.textContent = "Open Steam";
    $("#hint").textContent = "No token saved for this entry. Add it again with username----token to log in from here.";
  } else {
    label.textContent = "Open Steam";
    $("#hint").textContent = preview ? "Preview · Steam opens in the Windows app." : "Add an account with username----token, or open Steam to sign in.";
  }
}

async function manualCheck(account, button) {
  button.disabled = true;
  const label = button.lastChild;
  label.textContent = "Checking…";
  probePublic(account.sid);
  await probeDeep(account.sid, true);
  button.disabled = false;
  label.textContent = "Check again";
  paintStatus();
}

async function checkInventory(account, button) {
  button.disabled = true;
  const label = button.lastChild;
  label.textContent = "Checking…";
  try {
    const value = await call("probe_inventory", { sid: account.sid });
    reports[account.sid] = { ...reportOf(account), invValue: value, invAt: nowSec() };
    const dd = $("#invVal");
    if (dd && selected === account) {
      dd.textContent = "$" + value.toFixed(2);
      dd.classList.remove("muted");
    }
    notify("Inventory estimated at $" + value.toFixed(2));
  } catch (error) {
    notify(String(error));
  } finally {
    button.disabled = false;
    label.textContent = "Inventory";
  }
}

async function probePublic(sid) {
  try {
    const report = await call("probe_public", { sid });
    if (report) {
      reports[sid] = { ...reports[sid], ...report };
      repaint(bySid(sid));
    }
  } catch {}
}

async function probeDeep(sid, manual) {
  probing[sid] = "checking";
  repaint(bySid(sid));
  try {
    const report = await call("probe_deep", { sid });
    reports[sid] = { ...reports[sid], ...report };
    return report?.verdict ?? "unclear";
  } catch (error) {
    if (manual) notify(String(error));
    return "error";
  } finally {
    delete probing[sid];
    repaint(bySid(sid));
  }
}

async function runPublic(list) {
  publicLeft += list.length;
  paintStatus();
  let cursor = 0;
  const worker = async () => {
    while (cursor < list.length) {
      const account = list[cursor++];
      await probePublic(account.sid);
      publicLeft--;
      paintStatus();
      await sleep(PUBLIC_GAP);
    }
  };
  await Promise.all(Array.from({ length: Math.min(PUBLIC_WORKERS, list.length) }, worker));
}

const stale = (stamp, ttl) => !stamp || nowSec() - stamp > ttl;

async function runSweep(force) {
  if (sweep) return;
  paused = false;
  for (const account of accounts) {
    if (account.token && account.expires && nowSec() >= account.expires) {
      reports[account.sid] = { ...reportOf(account), verdict: "dead" };
    }
  }
  const tokenAccounts = accounts.filter(a => a.token);
  runPublic(tokenAccounts.filter(a => force || stale(reportOf(a).profileAt, PUBLIC_TTL)));
  let deep = tokenAccounts.filter(a => {
    if (a.expires && nowSec() >= a.expires) return false;
    if (force) return true;
    const report = reportOf(a);
    if (!report.deepAt || report.verdict === "unclear") return true;
    if (report.verdict === "dead") return false;
    return stale(report.deepAt, DEEP_TTL);
  });
  if (!force) deep = deep.slice(0, AUTO_CAP);
  if (!deep.length) {
    tokenAccounts.forEach(a => repaint(a));
    paintStatus();
    return;
  }
  for (const account of deep) probing[account.sid] = "queued";
  tokenAccounts.forEach(a => repaint(a));
  sweep = { total: deep.length, done: 0, stop: false };
  paintStatus();
  let misses = 0;
  for (const account of deep) {
    if (sweep.stop || paused) break;
    if (!bySid(account.sid)) {
      sweep.done++;
      continue;
    }
    paintStatus();
    const verdict = await probeDeep(account.sid, false);
    sweep.done++;
    if (verdict === "live" || verdict === "dead") misses = 0;
    else if (++misses >= FAIL_LIMIT) paused = true;
    if (sweep.done < sweep.total && !sweep.stop && !paused) await sleep(native ? DEEP_GAP : 150);
  }
  for (const account of deep) if (probing[account.sid] === "queued") delete probing[account.sid];
  sweep = null;
  tokenAccounts.forEach(a => repaint(a));
  paintStatus();
}

function paintStatus() {
  const status = $("#checkStatus");
  const button = $("#recheck");
  const running = !!sweep;
  button.title = running ? "Stop checking" : "Check all accounts";
  button.setAttribute("aria-label", button.title);
  button.replaceChildren(icon(running ? "stop" : "refresh"));
  status.classList.remove("warn");
  status.replaceChildren();
  const tokenAccounts = accounts.filter(a => a.token);
  if (running) {
    status.hidden = false;
    status.append(element("span", "", "spin"), element("span", "Checking " + Math.min(sweep.done + 1, sweep.total) + " of " + sweep.total));
  } else if (paused) {
    status.hidden = false;
    status.classList.add("warn");
    status.append(icon("alert"), element("span", "Checks paused, Steam looks busy. Try again in a few minutes."));
  } else if (publicLeft > 0) {
    status.hidden = false;
    status.append(element("span", "", "spin"), element("span", "Loading profiles"));
  } else if (tokenAccounts.length) {
    let bad = 0;
    let unchecked = 0;
    for (const account of tokenAccounts) {
      const state = tokenState(account);
      if (state === "invalid") bad++;
      else if (state === "unchecked" || state === "unknown") unchecked++;
    }
    status.hidden = false;
    if (bad) status.append(element("span", bad + " not working", "bad"));
    if (bad && unchecked) status.append(element("span", "·"));
    if (unchecked) status.append(element("span", unchecked + " not checked"));
    if (!bad && !unchecked) status.append(icon("check"), element("span", "All accounts checked"));
  } else {
    status.hidden = true;
  }
}

function onRecheck() {
  if (sweep) {
    sweep.stop = true;
    notify("Stopping after the current account.");
    return;
  }
  runSweep(true);
}

async function loadWarranty(account) {
  if (!account.token || account.noWarranty || account.warranty != null || warrantyTried.has(account.sid)) return;
  try {
    const info = await call("warranty", { sid: account.sid });
    const stored = entries.find(e => e.sid === account.sid);
    if (info && stored) {
      stored.warranty = info.ends;
      stored.noWarranty = info.none;
      account.warranty = info.ends;
      account.noWarranty = info.none;
    }
  } catch {}
  warrantyTried.add(account.sid);
  if (account === selected) renderDetail(false);
}

async function doLogin() {
  if (launch.disabled || !selected?.token) return;
  launch.disabled = true;
  const label = launch.lastElementChild;
  label.textContent = "Signing in…";
  try {
    const message = await call("sign_in", { sid: selected.sid });
    activeLogin = await call("active_login");
    notify(message);
  } catch (error) {
    notify(String(error));
  } finally {
    launch.disabled = false;
    paintFooter();
    if (selected) renderDetail(false);
  }
}

async function openSteam() {
  if (launch.disabled) return;
  if (!native) return notify("Preview only. Steam opens in the Windows app.");
  launch.disabled = true;
  const label = launch.lastElementChild;
  label.textContent = "Opening Steam…";
  try {
    await call("open_steam");
    label.textContent = "Sent to Steam";
    await sleep(3000);
  } catch (error) {
    notify(String(error));
  } finally {
    launch.disabled = false;
    paintFooter();
  }
}

launch.onclick = () => selected?.token ? doLogin() : openSteam();

async function enrollAccount() {
  const input = $("#credential");
  const error = addDialog.querySelector(".error");
  const button = $("#enroll");
  const line = input.value.trim();
  error.hidden = true;
  if (!line) {
    error.textContent = "Paste the account as username----token.";
    error.hidden = false;
    input.focus();
    return;
  }
  button.disabled = true;
  const label = button.textContent;
  button.textContent = "Adding…";
  const known = new Set(entries.map(e => e.sid));
  try {
    const view = await call("enroll", { line });
    const existed = known.has(view.sid);
    entries = entries.filter(e => e.sid !== view.sid);
    entries.push(view);
    if (view.sid && legacy.some(l => l.id === view.sid)) {
      legacy = legacy.filter(l => l.id !== view.sid);
      if (readable) {
        try { saveLegacy(); } catch {}
      }
    }
    rebuild();
    input.value = "";
    addDialog.close();
    const term = query.value.toLowerCase().trim();
    const persona = (reports[view.sid]?.persona || "").toLowerCase();
    if (term && !view.login.toLowerCase().includes(term) && !view.sid.includes(term) && !persona.includes(term)) query.value = "";
    renderList(view.sid);
    const account = bySid(view.sid);
    notify((existed ? "Updated " : "Added ") + view.login + ".");
    if (account) {
      loadWarranty(account);
      probePublic(account.sid);
      probeDeep(account.sid, false).then(paintStatus);
    }
  } catch (failure) {
    error.textContent = String(failure);
    error.hidden = false;
  } finally {
    button.disabled = false;
    button.textContent = label;
  }
}

$("#enroll").onclick = enrollAccount;
$("#credential").addEventListener("keydown", event => {
  if (event.key === "Enter") enrollAccount();
});
addDialog.onclose = () => {
  $("#credential").value = "";
  addDialog.querySelector(".error").hidden = true;
};

function confirmRemoval(account) {
  if (!accounts.length) return;
  const all = account === null;
  const count = accounts.length;
  pendingRemoval = account;
  $("#removeTitle").textContent = all ? "Delete all accounts?" : "Delete account?";
  const target = all ? (count === 1 ? "the only saved account" : "all " + count + " saved accounts") :
    account.name + (account.sid ? " (" + account.sid + ")" : "");
  const hidden = all && visible.length < count ? " This includes accounts hidden by search." : "";
  const tokenNote = !all && account.token ? " Keep a copy of the token if you still need it." : "";
  $("#removeDescription").textContent = "Delete " + target + " from this list?" + hidden + tokenNote +
    " This can’t be undone. Steam accounts are unaffected.";
  $("#remove").textContent = all ? "Delete all" : "Delete";
  removeDialog.querySelector(".error").hidden = true;
  removeDialog.showModal();
}

async function commitRemoval() {
  const button = $("#remove");
  const error = removeDialog.querySelector(".error");
  button.disabled = true;
  try {
    if (pendingRemoval === null) {
      await call("purge");
      entries = [];
      reports = {};
      if (readable && legacy.length) {
        legacy = [];
        saveLegacy();
      }
      rebuild();
      removeDialog.close();
      query.value = "";
      renderList();
      paintStatus();
      notify("All accounts deleted from this list");
      return;
    }
    const account = pendingRemoval;
    const keep = selected?.key;
    const wasSelected = selected === account;
    const neighbor = (visible[visible.indexOf(account) + 1] ?? visible[visible.indexOf(account) - 1])?.key;
    const offset = list.scrollTop;
    if (account.token) {
      await call("dismiss", { sid: account.sid });
      entries = entries.filter(e => e.sid !== account.sid);
      delete reports[account.sid];
    } else {
      legacy = legacy.filter(l => l !== account.legacy);
      if (readable) saveLegacy();
    }
    rebuild();
    removeDialog.close();
    const chosen = wasSelected ? neighbor : keep;
    renderList(chosen);
    if (!wasSelected && selected) {
      list.scrollTop = offset;
      renderRows();
    }
    paintStatus();
    notify("Account deleted from this list");
  } catch (failure) {
    error.textContent = String(failure);
    error.hidden = false;
  } finally {
    button.disabled = false;
  }
}

$("#deleteAll").onclick = () => confirmRemoval(null);
$("#remove").onclick = commitRemoval;
removeDialog.onclose = () => { pendingRemoval = undefined; };

function confirmAction({ title, text, label, danger = false, run }) {
  $("#confirmTitle").textContent = title;
  $("#confirmDescription").textContent = text;
  const button = $("#confirmAction");
  button.textContent = label;
  button.className = danger ? "danger" : "primary";
  button.onclick = async () => {
    confirmDialog.close();
    await run();
  };
  confirmDialog.showModal();
}

function openSettings() {
  $("#apiKey").value = "";
  $("#apiKey").placeholder = keyed ? "Key saved. Paste a new one to replace it." : "Paste your key here";
  const state = $("#keyState");
  state.replaceChildren(icon(keyed ? "check" : "key"), element("span", keyed ? "A key is saved on this PC" : "No key saved"));
  state.className = "keyState" + (keyed ? " on" : "");
  $("#keyClear").hidden = !keyed;
  $("#adminRestart").hidden = elevated;
  $("#versionLine").textContent = "NFA Loader v" + APP_VERSION;
  settingsDialog.showModal();
}

async function saveKey(key) {
  try {
    keyed = await call("save_key", { key });
    settingsDialog.close();
    notify(keyed ? "API key saved." : "API key removed.");
    if (keyed) {
      runPublic(accounts.filter(a => a.token));
      accounts.filter(a => a.token).forEach(a => repaint(a));
    }
  } catch (error) {
    notify(String(error));
  }
}

$("#settings").onclick = openSettings;
$("#keySave").onclick = () => {
  const key = $("#apiKey").value.trim();
  if (!key) {
    if (keyed) settingsDialog.close();
    else notify("Paste a key first, or close this dialog.");
    return;
  }
  saveKey(key);
};
$("#keyClear").onclick = () => saveKey("");
$("#keyLink").onclick = event => {
  event.preventDefault();
  call("open_link", { url: "https://steamcommunity.com/dev/apikey" }).catch(() => {});
};
$("#signOut").onclick = () => confirmAction({
  title: "Log out of Steam?",
  text: "Steam closes and will ask which account to use next time it opens. Your saved list here is untouched.",
  label: "Log out",
  run: async () => {
    try {
      notify(await call("sign_out"));
      activeLogin = await call("active_login");
      if (selected) renderDetail(false);
      paintFooter();
    } catch (error) {
      notify(String(error));
    }
  }
});
$("#wipeSteam").onclick = () => confirmAction({
  title: "Clear Steam data?",
  text: "This signs every account out of Steam on this PC and closes Steam. Your saved accounts in NFA Loader are not touched.",
  label: "Clear Steam",
  danger: true,
  run: async () => {
    try {
      notify(await call("wipe_steam"));
      activeLogin = await call("active_login");
      if (selected) renderDetail(false);
      paintFooter();
    } catch (error) {
      notify(String(error));
    }
  }
});
$("#adminRestart").onclick = () => call("elevate").catch(() => {});

async function checkRelease() {
  try {
    const info = await call("release_info");
    if (!info?.available) return;
    confirmAction({
      title: "Update available",
      text: "You have v" + info.current + ". The newest is v" + info.latest + ". Download it from GitHub and replace this file.",
      label: "Get the update",
      run: () => call("open_link", { url: info.url || "https://github.com/shefu223/steam-token-login-tool/releases/latest" }).catch(() => {})
    });
  } catch {}
}

function tick() {
  if (!selected?.token) return;
  const warranty = $("#warrantyVal");
  if (warranty) {
    const text = warrantyText(selected);
    if (warranty.textContent !== text) warranty.textContent = text;
  }
  const cooldown = $("#cooldownVal");
  if (cooldown) {
    const text = cooldownText(reportOf(selected));
    if (cooldown.textContent !== text) cooldown.textContent = text;
  }
  if (selected.expires && nowSec() === selected.expires) repaint(selected);
}

async function start() {
  hydrate(document);
  for (const t of document.querySelectorAll("template")) hydrate(t.content);
  document.body.classList.toggle("browser", !native);
  document.body.classList.add("initial");
  for (const [id, method] of [["minimize","minimize"], ["maximize","toggleMaximize"], ["close","close"]]) {
    $("#" + id).onclick = async () => {
      if (!windowApi) return notify("Window controls are available in the desktop app.");
      try { await windowApi[method](); } catch { notify("Windows couldn’t change the window. Please try again."); }
    };
  }
  if (preview) {
    $("#pasteHint").textContent = "Preview only. Paste any username----token sample. Nothing is saved or sent.";
    $("#statusHelp").textContent = "A checkmark marks your selection. Green and red dots reflect valid and invalid tokens in the sample snapshot.";
    $("#source").textContent = "This preview uses saved sample data. Reload to restore it.";
    await new Promise((resolve, reject) => {
      const script = element("script");
      script.src = "../preview/data.js";
      script.onload = resolve;
      script.onerror = reject;
      document.head.append(script);
    });
  }
  try {
    legacy = readLegacy();
  } catch {
    readable = false;
    legacy = [];
    $("#notice").textContent = "Couldn’t load names saved by the old version. New accounts still work.";
    $("#notice").hidden = false;
  }
  if (native || preview) {
    try {
      const boot = await call("roster");
      entries = boot.entries ?? [];
      for (const report of boot.reports ?? []) reports[report.sid] = report;
      activeLogin = boot.active;
      elevated = boot.elevated;
      keyed = boot.keyed;
    } catch {
      notify("Couldn’t load your accounts. Restart NFA Loader to retry.");
    }
  }
  rebuild();
  query.oninput = () => renderList();
  $("#add").onclick = () => addDialog.showModal();
  $("#recheck").onclick = onRecheck;
  resizeList();
  new ResizeObserver(resizeList).observe(list);
  list.addEventListener("scroll", renderRows, {passive:true});
  $("#help").onclick = () => $("#about").showModal();
  document.querySelectorAll("[data-close]").forEach(b => b.onclick = () => b.closest("dialog").close());
  document.addEventListener("keydown", event => {
    if ($("dialog[open]")) return;
    if ((event.ctrlKey || event.metaKey) && ["k","f"].includes(event.key.toLowerCase())) {
      event.preventDefault();
      query.focus();
      query.select();
    }
    if (event.key === "Enter" && event.target === query) reveal(visible.indexOf(selected), true);
    if (!event.target.matches(".row")) return;
    const index = Number(event.target.dataset.index);
    if (event.key === "Delete") {
      event.preventDefault();
      confirmRemoval(visible[index]);
      return;
    }
    const next = {ArrowUp:index - 1, ArrowDown:index + 1, Home:0, End:visible.length - 1}[event.key];
    if (Number.isInteger(next)) {
      event.preventDefault();
      if (!visible[next]) return;
      reveal(next, true);
      selectAccount(visible[next]);
    }
  });
  renderList();
  paintStatus();
  if (!elevated) notify("Not running as admin. If login fails, restart as admin from Settings.");
  accounts.filter(a => a.token).forEach(a => loadWarranty(a));
  runSweep(false);
  checkRelease();
  setInterval(tick, 1000);
  setTimeout(() => document.body.classList.remove("initial"), 450);
}

start();
