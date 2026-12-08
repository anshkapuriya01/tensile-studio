# OpenTelemetry Setup

Reference for `observability-and-reliability`. Package names and flags change;
check the linked docs for the installed version before copying.

## Local backend for testing

```bash
# All-in-one: OTLP collector + Tempo (traces) + Prometheus/Mimir (metrics) + Loki (logs) + Grafana on :3000
docker run --rm -p 3000:3000 -p 4317:4317 -p 4318:4318 grafana/otel-lgtm
# or Jaeger for traces only (UI on :16686)
docker run --rm -p 16686:16686 -p 4317:4317 -p 4318:4318 jaegertracing/jaeger:latest
```

Point the app at it with standard env vars (all SDKs read these):

```bash
export OTEL_SERVICE_NAME=billing-api
export OTEL_EXPORTER_OTLP_ENDPOINT=http://localhost:4318
export OTEL_EXPORTER_OTLP_PROTOCOL=http/protobuf
export OTEL_RESOURCE_ATTRIBUTES=deployment.environment.name=dev,service.version=1.4.2
export OTEL_TRACES_SAMPLER=parentbased_traceidratio OTEL_TRACES_SAMPLER_ARG=1.0   # lower in prod
```

## Node.js (Express, Fastify, Hono on Node)

```bash
npm i @opentelemetry/sdk-node @opentelemetry/auto-instrumentations-node \
      @opentelemetry/exporter-trace-otlp-http @opentelemetry/exporter-metrics-otlp-http @opentelemetry/sdk-metrics
```

```ts
// instrumentation.ts — must load before the app imports http/express/pg
import { NodeSDK } from "@opentelemetry/sdk-node";
import { getNodeAutoInstrumentations } from "@opentelemetry/auto-instrumentations-node";
import { OTLPTraceExporter } from "@opentelemetry/exporter-trace-otlp-http";
import { OTLPMetricExporter } from "@opentelemetry/exporter-metrics-otlp-http";
import { PeriodicExportingMetricReader } from "@opentelemetry/sdk-metrics";

export const otelSdk = new NodeSDK({
  traceExporter: new OTLPTraceExporter(),
  metricReader: new PeriodicExportingMetricReader({ exporter: new OTLPMetricExporter() }),
  instrumentations: [getNodeAutoInstrumentations({ "@opentelemetry/instrumentation-fs": { enabled: false } })],
});
otelSdk.start();
```

Run with `node --import ./dist/instrumentation.js ./dist/server.js` (ESM) or
`node --require ./dist/instrumentation.js ...` (CJS). Zero-code option:
`node --require @opentelemetry/auto-instrumentations-node/register server.js`.

Manual span around a business step:

```ts
import { trace, SpanStatusCode } from "@opentelemetry/api";
const tracer = trace.getTracer("billing");
export async function chargeInvoice(id: string) {
  return tracer.startActiveSpan("invoice.charge", async (span) => {
    span.setAttribute("invoice.id", id);          // IDs fine on spans, not on metric labels
    try { return await doCharge(id); }
    catch (e) { span.recordException(e as Error); span.setStatus({ code: SpanStatusCode.ERROR }); throw e; }
    finally { span.end(); }
  });
}
```

Pino log correlation: `@opentelemetry/instrumentation-pino` (included in the
auto-instrumentations) adds `trace_id` and `span_id` to log records.

## Next.js

```ts
// instrumentation.ts at the project root (or src/)
import { registerOTel } from "@vercel/otel";
export function register() {
  registerOTel({ serviceName: "web" });
}
```

Next.js emits spans for route handlers, rendering and `fetch`. For custom
Node-only setup, use the NodeSDK above inside `register()` guarded by
`if (process.env.NEXT_RUNTIME === "nodejs")`.

## Python (FastAPI, Flask, Django)

```bash
pip install opentelemetry-distro opentelemetry-exporter-otlp
opentelemetry-bootstrap -a install          # installs instrumentations for detected libraries
opentelemetry-instrument uvicorn app.main:app --host 0.0.0.0 --port 8000
```

Auto-instrumentation does not work with `uvicorn --reload`, and with
pre-fork servers (Gunicorn workers) initialise the SDK per worker
(`post_fork` hook) or use the programmatic setup:

```python
from opentelemetry import trace
from opentelemetry.sdk.resources import Resource
from opentelemetry.sdk.trace import TracerProvider
from opentelemetry.sdk.trace.export import BatchSpanProcessor
from opentelemetry.exporter.otlp.proto.http.trace_exporter import OTLPSpanExporter
from opentelemetry.instrumentation.fastapi import FastAPIInstrumentor

provider = TracerProvider(resource=Resource.create({"service.name": "billing-api"}))
provider.add_span_processor(BatchSpanProcessor(OTLPSpanExporter()))
trace.set_tracer_provider(provider)
FastAPIInstrumentor.instrument_app(app)

tracer = trace.get_tracer("billing")
with tracer.start_as_current_span("invoice.charge") as span:
    span.set_attribute("invoice.id", invoice_id)
```

Django: `opentelemetry-instrumentation-django` (auto via `opentelemetry-instrument
python manage.py runserver --noreload`, or `DjangoInstrumentor().instrument()` in
`manage.py`/`wsgi.py`). Add `opentelemetry-instrumentation-psycopg` /
`-sqlalchemy` / `-redis` / `-celery` / `-httpx` as needed.

Log correlation: `opentelemetry-instrumentation-logging` injects `otelTraceID`
and `otelSpanID` into `logging` records; with structlog, add a processor that
reads `trace.get_current_span().get_span_context()`.

## Sampling and cost

- Head sampling with `parentbased_traceidratio` keeps decisions consistent
  across services.
- Tail sampling (keep all errors and slow traces) belongs in the OpenTelemetry
  Collector (`tail_sampling` processor).
- Drop noisy spans (health checks, static files) with instrumentation config
  (`ignoreIncomingRequestHook` in Node HTTP, `OTEL_PYTHON_FASTAPI_EXCLUDED_URLS=livez,readyz`).

## Sources

- OpenTelemetry JS getting started: https://opentelemetry.io/docs/languages/js/getting-started/nodejs/
- OpenTelemetry Python zero-code: https://opentelemetry.io/docs/zero-code/python/
- SDK environment variables: https://opentelemetry.io/docs/specs/otel/configuration/sdk-environment-variables/
- Next.js OpenTelemetry guide: https://nextjs.org/docs/app/guides/open-telemetry
- grafana/otel-lgtm: https://github.com/grafana/docker-otel-lgtm
- Collector tail sampling: https://github.com/open-telemetry/opentelemetry-collector-contrib/tree/main/processor/tailsamplingprocessor
