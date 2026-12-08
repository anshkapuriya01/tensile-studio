const express = require("express");
const cors = require("cors");
const https = require("https");
const { exec } = require("child_process");
const app = express();

app.use(cors({ origin: "*" }));
const agent = new https.Agent({ rejectUnauthorized: false });

app.get("/users", async (req, res) => {
  const rows = await db.query(`SELECT * FROM users WHERE email = '${req.query.email}'`);
  res.json(rows);
});

app.post("/thumb", (req, res) => {
  exec(`convert ${req.body.file} out.png`, () => res.end());
});

app.get("/login/done", (req, res) => res.redirect(req.query.next));
app.listen(3000);
