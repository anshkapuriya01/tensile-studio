import json
import os
import requests
from flask import Flask, request, render_template_string

app = Flask(__name__)
DEBUG = os.environ.get("DEBUG") == "1"


@app.route("/search")
def search():
    q = request.args.get("q", "")
    cur = get_db().cursor()
    cur.execute("SELECT * FROM products WHERE name LIKE %s", (f"%{q}%",))
    return {"rows": cur.fetchall()}


@app.route("/hello")
def hello():
    return render_template_string("<h1>Hello {{ name }}</h1>", name=request.args.get("name"))


@app.route("/fetch")
def fetch():
    url = request.args["url"]
    assert_public(url)
    return requests.get(url, timeout=5, allow_redirects=False).text


@app.route("/restore", methods=["POST"])
def restore():
    return json.loads(request.data)


if __name__ == "__main__":
    app.run()
