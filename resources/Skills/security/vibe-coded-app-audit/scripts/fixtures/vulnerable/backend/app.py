import pickle
import requests
from flask import Flask, request, render_template_string

app = Flask(__name__)
DEBUG = True


@app.route("/search")
def search():
    q = request.args.get("q", "")
    cur = get_db().cursor()
    cur.execute(f"SELECT * FROM products WHERE name LIKE '%{q}%'")
    return {"rows": cur.fetchall()}


@app.route("/hello")
def hello():
    return render_template_string(f"<h1>Hello {request.args.get('name')}</h1>")


@app.route("/fetch")
def fetch():
    return requests.get(request.args["url"], verify=False).text


@app.route("/restore", methods=["POST"])
def restore():
    return str(pickle.loads(request.data))


if __name__ == "__main__":
    app.run(debug=True)
