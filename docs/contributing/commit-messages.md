# Commit Message Guidelines

Here is a sample commit message:

```
avm2: Reject the shader blend mode in Flash Player 9

Flash Player 9 throws for blendMode = "shader", as the shader blend mode
was added in Flash Player 10. Later versions accept it in SWFs of any
version.
```

Some changes need more context.
This one explains the problem, what Flash Player does, and how the fix works:

```
desktop: Coalesce mouse move events

Every CursorMoved was sent to the player right away, so when a movie
had slow mouse handlers, the moves that queued up while it was busy
were all run one after another, and the movie fell further and further
behind the cursor, even freezing in some conditions.

Flash Player doesn't queue mouse moves. Moves that happen while the
movie is busy are skipped, and only the latest position is delivered.

Now CursorMoved only records the position. The pending move is sent to
the player before any other window event is handled, so a click still
happens at the right position, and in about_to_wait, when there are no
more events to handle.
```

## First line

* If applicable, prefix the first line with a tag indicating the relevant area
  of changes:
  * `core:`
  * `desktop:`
  * `web:`
  * `avm1:`
  * `avm2:`
  * `swf:`
  * `render:`
  * `wgpu:`
  * `text:`
  * `docs:`
  * `chore:`
  * `tests:`
  * `ci:`
* Capitalize the first letter following the tag.
* Use the present tense and imperative mood ("fix", not "fixed" nor "fixes").
* Use just plain text, do not refer to any issues, PRs, or commits.

## Description

* Write more detailed info on following lines when applicable.
  **Note: it's usually applicable.**
* Explain why you are making the change, do not only describe what the code
  does.
  Add all required context so that people working on it in the future can see
  the big picture of your changes.
* Each commit message should describe its own changes, even if the pull request
  describes them too.
  Pull requests are specific to GitHub and are not saved in the repository's
  history, so the context has to be available to everyone who uses the
  repository, not only to GitHub users.
* If you need to reference issues, PRs, or commits, do it here.
* Do not use keywords to close/address issues ("close #23"), do it in the PR
  description instead.

## Line length

Limit line length to 72 characters, both in the first line and in the
description.

## Commits made with AI tools

* Every commit must have a human author, do not list an AI agent as the author.
* Do not list agents in `Co-authored-by:` trailers.
  If an agent helped produce the patch, say so in the description or use an
  `Assisted-by:` trailer.

See the [AI Tool Use Policy](../../CONTRIBUTING.md#ai-tool-use-policy) for the
full set of rules.
