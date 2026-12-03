# provider-interface Specification

## Purpose

Provider-agnostic inference: talk to any OpenAI-compatible `/chat/completions` endpoint
(Inceptron, Ollama, …) through one blocking client, with keys resolved from the environment
and provider-specific knobs merged in without ever overwriting the engine's core fields.

## Requirements

### Requirement: OpenAI-compatible inference client
The system SHALL send chat-completion requests to any provider exposing an
OpenAI-compatible `/chat/completions` endpoint, configured via `base_url`, `model`,
optional `api_key` or `api_key_env`, `temperature`, and optional `payload_extra`.

#### Scenario: Calling Inceptron
- **WHEN** config sets base_url to `https://api.inceptron.io/v1`, a model id, and an env var key
- **THEN** a POST to `<base_url>/chat/completions` is made with the model, messages, and temperature
- **AND** an `Authorization: Bearer` header carries the resolved key

#### Scenario: Calling a local provider without credentials
- **WHEN** config sets base_url to `http://localhost:11434/v1` and defines neither api_key nor api_key_env
- **THEN** the request is sent without an Authorization header

#### Scenario: Provider-specific payload knobs
- **WHEN** `payload_extra` is present in config (e.g. `reasoning_effort = "low"`)
- **THEN** its keys are merged into the JSON request body verbatim
- **AND** they do not overwrite the core fields (model, messages, temperature) already set

#### Scenario: Provider returns an unusable response
- **WHEN** the response lacks `choices[0].message.content` or returns a non-2xx status
- **THEN** the tick reports the failure and exits non-zero without writing any frame
