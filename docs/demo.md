# Demonstration

From the native macOS desktop, select **HTTP error**, leave the status at **503** and probability at **100%**, and start the proxy with the default loopback address. Then send a request with a disposable test header:

```sh
curl -i -H 'Authorization: Bearer local-test' \
  'http://127.0.0.1:8080/health?test=smoke'
```

The native smoke test returned the following status and body:

```text
HTTP/1.1 503 Service Unavailable

FaultLab injected an HTTP error
```

The inspector showed one request and one failure. The row displayed **GET**, **/health**, **503**, and **Injected**. In details, the value of `authorization` was `[masked]`. The query was omitted. Stopping the proxy preserved the recorded result.

The optimized macOS bundle also forwarded `GET /health` to the local fixture and returned HTTP 200 with `{"ok":true}`. Its inspector recorded one success.
