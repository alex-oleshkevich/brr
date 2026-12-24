<p align="center">
  <img src="docs/images/mascot.svg" width="180" alt="The brr mascot: a small browser window shivering in a woolly hat and a scarf">
</p>

# brr

## Introduction

brr installs real browsers, runs them from saved profiles and keeps track of their tabs. You may drive it from your terminal, from an AI agent over MCP, from your own code over REST, or from its web UI.

A profile keeps its cookies and logins between runs, or starts clean every time if you prefer. brr works with Chrome, Chromium, Brave, Edge and Camoufox, a Firefox-based browser made to avoid bot detection. It closes browsers that sit idle and limits how many run at once.

You may also give profiles a proxy, isolate each browser in Docker, or run browsers on another machine over SSH. Logins live in an encrypted vault or in Bitwarden, so an agent can log in without seeing the password. When a site shows a captcha, you can take over the tab from the web UI.

## Installation

brr runs on Linux, on x86_64 and aarch64:

```sh
curl -fsSL https://raw.githubusercontent.com/alex-oleshkevich/brr/main/install.sh | sh
```

The installer places `brr` in `~/.local/bin`. You may set `BRR_INSTALL_DIR` to install it elsewhere, or `BRR_VERSION` to pick a version. To build from source instead, run `just install`; you will need Rust 1.96 or newer, bun and just.

## Quick start

First, install a browser. The download runs in the background, so wait until `build list` says `installed`:

```sh
brr build install --source chrome
brr build list
```

Next, create a profile and launch it:

```sh
brr profile create my-first --template chromium-headless
brr profile launch my-first --url https://example.com
```

The `launch` command prints the id of the tab it opened, which you may pass to any `tab` command:

```sh
brr tab get-markdown --tab-id 01M7NBVMKF44AM0TJ1HNPB6MA3
```

While the browser is running, you may watch it at http://127.0.0.1:9898. If you only need to read one page, you may skip the profile:

```sh
brr shot markdown https://example.com
```

Add `--help` to any command to see its options and examples.

## Connecting an AI agent

To give your agent a browser, add the `brr mcp` command to its MCP servers. The [agent documentation](docs/how-to/connect-an-ai-agent.md) shows the configuration for Claude Code, Codex and other clients.

## Security

> [!WARNING]
> By default, brr has no authentication. Anyone who can reach its port, including web pages open in your own browser, can control your logged-in profiles and use your stored logins.

For this reason, brr listens on `127.0.0.1` unless you change it. Before opening it to other machines, you should [set up an operator key](docs/explanation/security.md).

## Learning brr

If you are new to brr, start with the [tutorial](docs/tutorial.md) and the main [concepts](docs/explanation/concepts.md). The guides cover common tasks:

- [Running brr as a service](docs/how-to/run-as-a-service.md) or [in Docker](deploy/README.md)
- [Isolating browsers in Docker](docs/how-to/isolate-browsers-in-docker.md)
- [Running browsers on another machine](docs/how-to/add-a-remote-host.md)
- [Using a proxy](docs/how-to/use-a-proxy.md)
- [Saving logins](docs/how-to/save-logins.md)
- [Driving your everyday Chrome](extension/README.md)

You may also consult the [CLI](docs/reference/cli.md), [configuration](docs/reference/configuration.md) and [HTTP API](docs/reference/http-api.md) references, or the [glossary](GLOSSARY.md).

## License

brr is open-source software licensed under the [BSD-3-Clause license](LICENSE).
