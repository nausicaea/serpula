# Writing rules (ASD-STE100)

We write all documentation in ASD-STE100 Simplified Technical English.
These are the most important rules for this project.

## Words

1. Use the approved words of the STE dictionary when possible.
2. Use one word for one meaning. For example, always use "snapshot", not "backup copy" or "version".
3. Use technical names (for example "restic", "launchd", "Task Scheduler", "ntfy") without change.
4. Do not use phrasal verbs ("set up" → "prepare", "find out" → "examine").

## Sentences

1. Write a maximum of 20 words in a procedural sentence.
2. Write a maximum of 25 words in a descriptive sentence.
3. Use the active voice.
4. Write one instruction in each sentence.
5. Use the imperative in procedures ("Load the agent.").
6. Put a warning or a caution before the related instruction.

## Paragraphs and procedures

1. Write one topic in each paragraph.
2. Write a maximum of 6 sentences in a paragraph.
3. Number the steps of a procedure.
4. Start the title of a procedure with "Procedure:".

## Terms of this project

| Term | Meaning |
| --- | --- |
| Launchd agent | A plist file in `~/Library/LaunchAgents` that starts serpula on a schedule (macOS). |
| Scheduled job | A launchd agent, a Task Scheduler task or a systemd timer that starts serpula on a schedule. |
| systemd timer | A `.timer` unit and its `.service` unit in `~/.config/systemd/user` (Linux). |
| Task | A Task Scheduler task in the folder `\net.nausicaea.serpula` (Windows). |
| Secrets file | The file with the restic password, the access keys and the ntfy topic. |
| Snapshot | One backup in the restic repository. |
| Topic | The name of the ntfy channel that gets the notifications. |
