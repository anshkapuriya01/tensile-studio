const express = require("express");
const helmet = require("helmet");
const cors = require("cors");
const { execFile } = require("child_process");
const app = express();
app.use(helmet());
const allowed = new Set(["https://app.example.com"]);
app.use(cors({ origin: (origin, cb) => cb(null, !origin || allowed.has(origin)), credentials: true }));

app.get("/users", async (req, res) => {
  const rows = await db.query("SELECT * FROM users WHERE email = $1", [req.query.email]);
  res.json(rows);
});

app.post("/thumb", (req, res) => {
  execFile("convert", ["--", safeName(req.body.file), "out.png"], () => res.end());
});

app.get("/login/done", (req, res) => {
  const next = String(req.query.next || "/");
  res.redirect(next.startsWith("/") && !next.startsWith("//") ? next : "/");
});
app.listen(3000);
