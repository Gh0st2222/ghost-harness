# Contributing to Ghost

Bug reports, ideas and pull requests are welcome.

## Reporting a bug

[Open an issue](https://github.com/Gh0st2222/ghost-harness/issues/new) with what you did, what you expected, what happened instead, and your Windows and Ghost versions. Remove keys, private paths and file contents from logs and screenshots first.

## Changing the code

1. For anything larger than a small fix, open an issue first, so nobody works for nothing.
2. Fork the repository and make a branch.
3. Build it with `.\build.ps1`. [Building and testing](docs/BUILDING.md) lists what you need and all the checks. [The plan](docs/PLAN.md) explains why things are the way they are.
4. Keep the pull request to one topic. Follow the style of the code around it, and add a test when you fix a bug or add a feature.
5. Run `cargo test`, and the app test that covers your change. If you changed a skill, run `python skills/check.py`. It expects a fixed number of skills, so change that number when you add one.
6. Say in the pull request what changes, why, and how you tested it. Add before and after pictures for anything visible.

## Your rights and mine

You keep the copyright in what you contribute. By opening a pull request you confirm that you wrote the contribution or may pass it on, and you agree that:

- it is published under the project's [licence](LICENSE.md), and
- Gh0st2222 may also use it and license it to others under different terms, including [paid ones](COMMERCIAL.md), without owing you a payment.

The second point is needed so that one agreement can cover the whole project. If you can't accept it, please open an issue with your idea instead.
