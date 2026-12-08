#!/usr/bin/env python3
"""Tensile Studio runner for AirLLM (layer-by-layer inference).

Reads one JSON request on stdin: {"model", "prompt", "system", "max_new_tokens"}.
Writes JSON lines on stdout: {"type": "status"|"token"|"usage"|"error"|"done", ...}.
"""
import json
import sys
import threading


def emit(kind, **fields):
    fields["type"] = kind
    sys.stdout.write(json.dumps(fields) + "\n")
    sys.stdout.flush()


def main():
    try:
        req = json.loads(sys.stdin.read() or "{}")
    except json.JSONDecodeError as exc:
        emit("error", message=f"bad request: {exc}")
        return 2
    model_id = req.get("model")
    if not model_id:
        emit("error", message="no model given")
        return 2
    max_new = int(req.get("max_new_tokens") or 1024)

    emit("status", message="Importing AirLLM")
    try:
        from airllm import AutoModel
    except Exception as exc:  # noqa: BLE001 - report any import failure to the app
        emit("error", message=f"AirLLM is not importable: {exc}")
        return 1

    emit("status", message=f"Preparing {model_id} (the first run splits it into layers on disk)")
    try:
        model = AutoModel.from_pretrained(model_id)
    except Exception as exc:  # noqa: BLE001
        emit("error", message=f"could not load {model_id}: {exc}")
        return 1

    tok = model.tokenizer
    messages = []
    if req.get("system"):
        messages.append({"role": "system", "content": req["system"]})
    messages.append({"role": "user", "content": req.get("prompt", "")})

    try:
        enc = tok.apply_chat_template(messages, add_generation_prompt=True, return_tensors="pt", return_dict=True)
        input_ids = enc["input_ids"]
    except Exception:  # noqa: BLE001 - base models have no chat template
        text = "\n\n".join(m["content"] for m in messages)
        input_ids = tok([text], return_tensors="pt", return_attention_mask=False, padding=False)["input_ids"]
    prompt_tokens = int(input_ids.shape[-1])
    emit("status", message=f"Generating ({prompt_tokens} prompt tokens, one layer at a time)")

    device = getattr(model, "device", None)
    ids = input_ids.to(device) if device is not None and hasattr(input_ids, "to") else input_ids

    produced = []
    try:
        from transformers import TextIteratorStreamer

        streamer = TextIteratorStreamer(tok, skip_prompt=True, skip_special_tokens=True)
        result = {}

        def work():
            try:
                result["out"] = model.generate(ids, max_new_tokens=max_new, use_cache=True, streamer=streamer)
            except Exception as exc:  # noqa: BLE001
                result["err"] = exc
                streamer.end()

        t = threading.Thread(target=work, daemon=True)
        t.start()
        for piece in streamer:
            if piece:
                produced.append(piece)
                emit("token", text=piece)
        t.join()
        if "err" in result:
            raise result["err"]
    except TypeError:
        # Some AirLLM backends (MLX on macOS) do not accept a streamer: generate in one go.
        out = model.generate(ids, max_new_tokens=max_new, use_cache=True, return_dict_in_generate=True)
        seq = out.sequences[0] if hasattr(out, "sequences") else out[0]
        text = tok.decode(seq[prompt_tokens:], skip_special_tokens=True)
        produced.append(text)
        emit("token", text=text)
    except Exception as exc:  # noqa: BLE001
        emit("error", message=str(exc))
        return 1

    output_text = "".join(produced)
    try:
        output_tokens = len(tok(output_text)["input_ids"])
    except Exception:  # noqa: BLE001
        output_tokens = max(1, len(output_text) // 4)
    emit("usage", input=prompt_tokens, output=output_tokens)
    emit("done")
    return 0


if __name__ == "__main__":
    sys.exit(main())
