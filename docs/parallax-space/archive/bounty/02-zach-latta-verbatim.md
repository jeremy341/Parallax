# Zach Latta: AI Tracker bounty posts, word for word

Public Slack, snapshot 27 November 2026. Author verified as Zach Latta (`zrl`, Slack ID `U09UE480JHH`). **35 authored messages or forwards**. Message text is copied as returned by Slack, without fixing spelling, punctuation, links, or Slack markup. Headings, source links, and notes outside the text blocks are editorial. The original announcement is first; everything else is chronological.

## Original $10,000 announcement · #zrl-land

[Open in Slack](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795045121671029)

```text
*AI time tracking*

Yesterday I wrote about <https://hackclub.slack.com/archives/C01FXNNF6F2/p1794951285026219|a vision for an AI native Hack Club>.

The hardest problem to solve is AI time tracking. How can we figure out how many hours of productive struggle someone spends toward a project when building it with AI?

So, to that end, I’m excited to announce the biggest bounty in Hack Club’s history: $10,000 USD to build an open source AI time tracking tool.

Here are the requirements:

1. It must be open source under the AGPLv3 license.

2. It must accurately track the hours of productive struggle that teenagers spend building awesome projects with AI, like this<https://cs2go.3kh0.net/| ><https://cs2go.3kh0.net/|Counter Strike 2> browser port by Rowan, age 17.

3. It must be meaningful and motivating to use in it and of itself, and not just an anti-fraud tool. Many teenagers are interested in self-improvement. This should be an amazing tool they want to install and use to self-improve, regardless of any You Ship, We Ship incentives. One of the things I love about <https://hackatime.hackclub.com/|Hackatime> is that it helps me track and feel motivated to work on personal projects I never submit to Hack Club programs.

4. It must track time passively. The best thing about<https://hackatime.hackclub.com/| >Hackatime is that you don’t need to think about time tracking. When you are in an intense flow state for hours working on your project, Hackatime counts that time. When you jump into your project for 5 minutes before school, Hackatime counts that time. When you are multitasking and jump between 5 different projects in an afternoon, Hackatime accurately counts that time for each project. This solution must work passively too.

5. It must have a centralized server with accounts, public-by-default user profiles, projects, git integration, and a stats dashboard that updates in real-time as time is logged.

6. It must be privacy friendly in its approach and be something most privacy conscious users are comfortable installing and using.

7. It must work with all AI models and all harnesses (or at least support the most popular ones starting out and have a plugin approach where integrations can be built for every use case in the future).

8. It must support all 3 popular operating systems (Windows, Mac, Linux) and work on low spec computers. The average Hack Clubber is on a 10 year old Windows laptop!

9. It must be trustworthy. When we ran<https://highseas.hackclub.com/| ><https://highseas.hackclub.com/|Hack Club High Seas>, the first event with Hackatime, most hours submitted were valid. In<https://stardance.hackclub.com/| ><https://stardance.hackclub.com/|Hack Club Stardance>, which ran this past summer, 123,400 Hackatime hours were submitted and so far we’ve only been able to approve 27,600 (which means we hand-reviewed and validated them as hours of productive struggle). Most of this isn’t fraud. Many were hours where we felt the person wasn’t pushing themselves, so we had to deflate to only the hours we felt could be justified as productive struggle. Another big contributor was people using AI without proper self-declaration. But the point holds: for the most part, an hour submitted via this new system should equal 1 hour of actual productive struggle toward a shipped project.

10. Submitted hours must be auditable by an external party (ex. program authors, reviewers, and Fraud Squad) to validate there is no time exaggeration, fraud, and that each hour is an actual hour of productive struggle. There can be different privacy guarantees for logged hours vs. submitted hours. For example, if it uses a timelapsing approach, perhaps the timelapses for all logged hours stay locally on your computer and only submitted hours are uploaded to the server.

11. The hosting cost cannot exceed $500 USD/month for 15,488 monthly active users logging 109,759 hours per month (these are Hackatime’s stats for the last 30 days). Hackatime’s hosting bill for its overpowered server is currently $213 USD/month. I just SSHed into its server and for the past hour it has averaged 10% of CPU use on a machine with 32 cores, 65 out of 192 GB of RAM, 1 out of 4 TB of storage, 1 MB/s of network activity, and 60 MB/s of disk read - so it still has plenty of headroom. The effective monthly hosting cost for Hackatime based on its resource usage is $55/month.

Criteria for acceptance: The first time tracking system that meets the above requirements and is used to track 1,000 weighted projects in the Hack Club Unified Projects DB wins this bounty. This can be a completely new piece of software, an improved version of<https://hackatime.hackclub.com/| >Hackatime or<https://lapse.hackclub.com/| ><https://lapse.hackclub.com/|Lapse>, or an approach we haven’t even thought of yet. This doesn’t need to be built on top of Hackatime.

This bounty is open to current Hack Clubbers, alumni, teen contractors, and staff. It can be won by an individual or a group, but if it’s won by a group there must be a group leader who submits on behalf of the group and is responsible for communicating the final split. If you are an existing contractor in Hack Club, you cannot log work hours toward this bounty - you must do this outside the scope of your existing contract unless otherwise approved by me and me alone. If you are Hack Club staff and pursue this completely outside of your normal workday, you are eligible for the full $10,000. If you pursue it during your workday, you will receive $5,000 instead of $10,000 because you will already be getting compensated for your time.
```

## #zrl-land · 2026-11-17 22:34:45 CET

[Open in Slack](https://hackclub.slack.com/archives/C01FXNNF6F2/p1794951285026219)

```text
*A vision for an AI native Hack Club*

AI is changing what it means to be a programmer. Soon it will change what it means to be a hardware engineer too.

A year ago, the projects in Hack Club that most relied on AI were slop. Today, many of the coolest projects built by Hack Clubbers are 100% written by AI - like<https://cs2go.3kh0.net/| ><https://cs2go.3kh0.net/|cs2go.3kh0.net>, a Counter-Strike 2 port to the browser by Rowan, age 17.

These cool projects take actual skill to build. You can’t one-shot them. Most people who use AI aren’t yet capable of building them. And learning how to use AI effectively to build stuff like this is actually a lot like learning to code. It’s a distinct skill, you get better at it through practice, and it applies across building many different types of projects.

Many of you probably heard about some of the Millennium Prize Problems being solved with AI. I’ve been enjoying reading Terrance Tao’s<https://terrytao.wordpress.com/| ><https://terrytao.wordpress.com/|blog>. He’s a famous mathematician and talks about how he uses AI. Interestingly, the way he uses AI is very similar to the way I see the most effective builders I know using it - and it’s different from how most people use AI. He and other mathematicians are practicing the same meta-skill that the best AI builders like Rowan in Hack Club have developed.

It’s clear that if Hack Club wants to help people become technically skilled, form lifelong friendships, and build personal agency, we need to have a better approach to AI than how we handle it today. If some of the coolest projects made by Hack Clubbers don’t count in most Hack Club programs, we need to improve our approach.

But how do we do that without rewarding slop?

Here’s my pitch for an AI native Hack Club:

1. We must solve AI time tracking. Hours of productive struggle toward shipped projects is still the right metric because one-shotting takes 2 minutes of productive struggle while intense reverse engineering takes dozens of hours, but <https://hackatime.hackclub.com/|Hackatime> doesn’t currently count how much time you are actively solving problems when building with AI. It just counts how active your AI agent is. We must either improve Hackatime to count this time accurately, or develop a new tool that can answer the question: “how many hours of productive struggle did I spend building this project?“. Importantly, not all hours of screen time or time prompting is productive struggle - if you are in<https://www.fast.ai/posts/2026-01-28-dark-flow/| ><https://www.fast.ai/posts/2026-01-28-dark-flow/|dark flow> or doing the same thing over and over again, that shouldn’t count.

2. We must do way more in-person events. How can we create a world where events like<https://haven.hackclub.com/| ><https://haven.hackclub.com/|Hack Club Haven> happen 5 times per year? Last weekend, 6,017 teenagers checked into an in-person Haven event on<https://attend.hackclub.com/| ><https://attend.hackclub.com/|Hack Club Attend>, 2,161 games were made by 4,843 teens for the theme “Bounce Back”, and 2,864 people gave feedback with an average<https://en.wikipedia.org/wiki/Net_promoter_score| ><https://en.wikipedia.org/wiki/Net_promoter_score|NPS> of 71 (scored from -100 to 100). That is absolutely incredible and probably the largest and highest quality high school game jam of all time! And there are 13 more Havens happening next weekend! We need to be doing stuff like this all the time. Hats off to the Haven team.

3. We must change the definition for what counts as a shipped project in Hack Club to include: “The project must do what it says it does”. The biggest problem with most AI slop projects is that they don’t actually work. Previously, whether a technical project was deployed was a pretty good proxy for whether it did what it said it did. Most people who put in the effort to ship their project also tested it to make sure it actually worked. AI has made it way easier to ship projects, so this is no longer a good enough proxy and we must start checking this ourselves.

4. We must introduce external feedback to You Ship, We Ships. My belief is that if you want to become great at building projects, the trifecta is as follows: 1) you must ship lots of projects, 2) you must spend many hours of productive struggle on those projects, 3) you must get and incorporate<https://en.wikipedia.org/wiki/Feedback| ><https://en.wikipedia.org/wiki/Feedback|feedback> from the outside world into your projects. Today we measure #1 and #2, but don’t yet measure #3 even though all the best projects in Hack Club include it.

We need to change this. The more hours of productive struggle you spend, the more you need feedback feeding back into your projects. That can look like getting actual users, posting your work on Reddit and getting people to engage with it, or just having instrumentation in place to see that your project actually works (ex. if you say your app has a login function, there needs to be analytics showing that people have actually logged in and used it - even if it’s a small number of people).

What if we built a free service like Hackatime that was kind of like <https://posthog.com/|Posthog>? Hack Clubbers could incorporate it into their apps and through that, they - and we - could see their projects getting external feedback through usage.

5. We must continue running incredible, life-changing, high-agency adventures like<https://youtu.be/dTGFOKblRc4| ><https://youtu.be/dTGFOKblRc4|Hack Club Fallout> in China,<https://youtu.be/kaEFv7e49mo| ><https://youtu.be/kaEFv7e49mo|Hack Club Undercity> in San Francisco,<https://youtu.be/2BID8_pGuqA| ><https://youtu.be/2BID8_pGuqA|The Hacker Zephyr> in a train across the USA, and<https://youtu.be/5G_g6yMLbMs| ><https://youtu.be/5G_g6yMLbMs|Hack Club Infill> in Denver. So many Hack Clubbers have formed their closest friendships and had formative experiences like traveling alone for the first time through these events.

Join upcoming ones like<https://phantom.hackclub.com/| ><https://phantom.hackclub.com/|Hack Club Phantom> in Philadelphia,<https://taiyaki.hackclub.com/| ><https://taiyaki.hackclub.com/|Hack Club Taiyaki> in Japan,<https://fallen.hackclub.com/| ><https://fallen.hackclub.com/|Hack Club Fallen> in China, and<https://crossroads.hackclub.com/| ><https://crossroads.hackclub.com/|Hack Club Crossroads> in a train across Europe!
```

## #hq · 2026-11-17 22:50:02 CET

[Open in Slack](https://hackclub.slack.com/archives/C0C78SG9L/p1794952202045979) · Contains a forward; the original is included separately below.

*Forward-only post: no additional wording by Zach. The forwarded original is reproduced in this file.*

## #bounty · 2026-11-19 00:40:28 CET

[Open in Slack](https://hackclub.slack.com/archives/C07MUPSKYUS/p1795045228133379) · Contains a forward; the original is included separately below.

```text
Yesterday I wrote about <https://hackclub.slack.com/archives/C01FXNNF6F2/p1794951285026219|a vision for an AI native Hack Club>.

The hardest problem to solve is AI time tracking. How can we figure out how many hours of productive struggle someone spends toward a project when building it with AI?

So, to that end, I’m excited to announce the biggest bounty in Hack Club’s history: $10,000 USD to build an open source AI time tracking tool.
```

## #bounty · 2026-11-19 00:40:39 CET

[Open in Slack](https://hackclub.slack.com/archives/C07MUPSKYUS/p1795045239358769)

```text
<@S07MP6ARA14> ^^
```

## #hq · 2026-11-19 00:43:50 CET

[Open in Slack](https://hackclub.slack.com/archives/C0C78SG9L/p1795045430905499) · Contains a forward; the original is included separately below.

*Forward-only post: no additional wording by Zach. The forwarded original is reproduced in this file.*

## #zrl-land · 2026-11-19 00:45:23 CET

[Open in Slack](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795045523264749?thread_ts=1795045121.671029&cid=C01FXNNF6F2)

```text
<@U0829HRSQ76|PianoMan0>: First person to meet the criteria, but note you actually need to get 1,000 weighted projects in the YSWS DB. Not just hours logged. So you need to actually get programs to use it. I hope this will lead to an explosion in new and interesting Hack Club programs. For example, we should have a reverse engineering games YSWS!
```

## #zrl-land · 2026-11-19 00:45:57 CET

[Open in Slack](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795045557054889?thread_ts=1795045121.671029&cid=C01FXNNF6F2)

```text
<@U06P19MEXEZ|anson>: We will work with Quality and Integrity to provide good guidance around how to use new time tracking tools
```

## #zrl-land · 2026-11-19 00:46:37 CET

[Open in Slack](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795045597390149?thread_ts=1795045121.671029&cid=C01FXNNF6F2)

```text
Yes!
```

## #zrl-land · 2026-11-19 00:46:56 CET

[Open in Slack](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795045616011869?thread_ts=1795045121.671029&cid=C01FXNNF6F2)

```text
<@U08R4Q9H8EB|Tanuki>: Yes, currently Lapse is not passive. You need to turn it on to start tracking
```

## #zrl-land · 2026-11-19 00:47:24 CET

[Open in Slack](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795045644256149?thread_ts=1795045121.671029&cid=C01FXNNF6F2)

```text
A sufficiently high quality implementation of a lookback mode could count as passive. Just think through that user story in point #4. Can your new software make that same user story possible? If yes, then that counts as passive.
```

## #zrl-land · 2026-11-19 00:49:38 CET

[Open in Slack](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795045778156379?thread_ts=1795045121.671029&cid=C01FXNNF6F2)

```text
Yes, 10,000 hours that actually make it into the YSWS DB. So your submission needs to actually be used by programs to track 10,000 hours that make it into the YSWS DB.
```

## #bounty · 2026-11-19 00:54:25 CET

[Open in Slack](https://hackclub.slack.com/archives/C07MUPSKYUS/p1795046065919549?thread_ts=1795045228.133379&cid=C07MUPSKYUS)

```text
If you collaborate with a new program to build the time tracking system for it, all program authors have access to unlimited free hosting as long as the usage is within reason
```

## #bounty · 2026-11-19 00:54:50 CET

[Open in Slack](https://hackclub.slack.com/archives/C07MUPSKYUS/p1795046090239659?thread_ts=1795045228.133379&cid=C07MUPSKYUS)

```text
And the YSWS Quality and Integrity will be providing guidance to program authors on how to use new time tracking systems, so they will be authorized to use new time tracking systems besides Hackatime
```

## #zrl-land · 2026-11-19 04:03:33 CET

[Open in Slack](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795057413645929?thread_ts=1795045121.671029&cid=C01FXNNF6F2)

```text
One of the most interesting questions to explore here is what is an hour of productive struggle? The goal is not to reward time in front of a computer. The goal is to reward productive struggle. Doing the same thing over and over again is not productive struggle. Not thinking hard or working hard is not productive struggle. There's a lot of flexibility in how we define that, and one of the things I'm most excited for with this project and this new phase of Hack Club is we now have the opportunity to explore a stronger definition of productive struggle. You can absolutely have productive struggle when working with Claude, and you can absolutely have no productive struggle when hand-coding stuff yourself.
```

## #zrl-land · 2026-11-19 04:05:50 CET

[Open in Slack](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795057550016809?thread_ts=1795045121.671029&cid=C01FXNNF6F2)

```text
If you want to understand how Hackatime works, the best thing you can probably do is export your Hackatime data from the dashboard and explore it.

Hackatime works with the concept of heartbeats that are sent every two minutes from your editor as you provide input to it, and heartbeats have metadata associated with them. The quality of the metadata varies depending on which Hackatime extension you're using, but usually includes the file path and the line number that you're on.
```

## #zrl-land · 2026-11-19 04:08:38 CET

[Open in Slack](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795057718493519?thread_ts=1795045121.671029&cid=C01FXNNF6F2)

```text
<@U091VPT4KK8|ali wali kali rally>: The more time I spend with more people who build awesome projects, the more I feel very strongly that hours of productive struggle is the right metric.

The reason why is that it doesn't penalize beginners. A beginner doing a beginner activity is still an hour of productive struggle. And it forces more advanced people to do bigger and better things because if they just keep doing the same thing over and over again, that's not an hour of productive struggle, that's just them doing the same thing. Productive struggle only occurs when you're outside of your comfort zone.

Most importantly, an hour of productive struggle is not an hour of time. You can spend an hour of time and have zero minutes of productive struggle. You can spend an hour of time but have 10 minutes of productive struggle. You can spend an hour of time and have an hour of productive struggle.

The goal of Hack Club is not to get people to spend lots of time in front of computers or to get teenagers to spend a lot of time soldering. The goal of Hack Club is to help teenagers get out of their comfort zone and spend a lot of time learning by building awesome projects, form lifelong friendships with other teens who share their passion, and build personal agency. You're only learning if you're pushing yourself and slightly outside your comfort zone, or in other words, if you're doing productive struggle.
```

## #zrl-land · 2026-11-19 04:10:39 CET

[Open in Slack](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795057839742699?thread_ts=1795045121.671029&cid=C01FXNNF6F2)

```text
In terms of privacy, the only requirement is that most privacy-conscious users would be comfortable using it. It doesn't need to be something every privacy-conscious user agrees with, but it also needs to be something that thousands of teenagers are willing to use. I'm not necessarily against webcams. I was surprised how willing people were to use Lapse when it first came out, so it might be OK. The only way to tell will be whether people are actually willing to use it.
```

## #zrl-land · 2026-11-19 04:11:18 CET

[Open in Slack](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795057878009229?thread_ts=1795045121.671029&cid=C01FXNNF6F2)

```text
For example, one world using a webcam might be okay would be if the webcam is used, but all the footage stays local and only gets submitted if you review it before you submit that time
```

## #zrl-land · 2026-11-19 04:37:39 CET

[Open in Slack](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795059459178809?thread_ts=1795045121.671029&cid=C01FXNNF6F2)

```text
I think step one is that we just need to get time tracking working at all.

In terms of productive struggle, I think there are a bunch of interesting techniques that we can explore, but we can't do anything around productive struggle without getting some basic time tracking in place.
```

## #zrl-land · 2026-11-19 04:41:37 CET

[Open in Slack](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795059697305449?thread_ts=1795045121.671029&cid=C01FXNNF6F2)

```text
<@U08TCSANHDX|1mon>: working for AI in hardware isn't a requirement for this bounty. It's a bonus but not a requirement
```

## #bounty · 2026-11-19 04:46:45 CET

[Open in Slack](https://hackclub.slack.com/archives/C07MUPSKYUS/p1795060005174099?thread_ts=1795045228.133379&cid=C07MUPSKYUS)

```text
No deadline. First to meet the requirements gets it
```

## #zrl-land · 2026-11-19 04:57:21 CET

[Open in Slack](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795060641291879?thread_ts=1795045121.671029&cid=C01FXNNF6F2)

```text
The issue with the current HackatimesAI tracking system is it tracks how many hours your AI agent spends working, but not how many hours you are working on the project. Currently, Hackatime's most accurate tracking relies on you manually typing code yourself in VS Code, but increasingly that's not what building the best projects looks like.
```

## #zrl-land · 2026-11-19 05:07:26 CET

[Open in Slack](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795061246146189?thread_ts=1795045121.671029&cid=C01FXNNF6F2)

```text
One thing I've been doing recently, over the past month or so as I've been thinking about stuff like this, is that I've been having a script on my computer take a screenshot of my screen every minute, and then occasionally having an AI go through those screenshots and try and estimate how many hours of productive struggle I spent each day.

It's interesting. In some ways it can feel really accurate, and in others it can feel way off. But it's gotten the gears in my head turning. I love the idea of folks running their own time-tracking experiments on themselves as we all try and form sophisticated opinions around this.
```

## #zrl-land · 2026-11-19 05:08:17 CET

[Open in Slack](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795061297764379?thread_ts=1795045121.671029&cid=C01FXNNF6F2)

```text
No, sorry. They need to be Hack Club alumns if they're too old for Hack Club.
```

## #zrl-land · 2026-11-19 05:08:43 CET

[Open in Slack](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795061323319519?thread_ts=1795045121.671029&cid=C01FXNNF6F2)

```text
Oh interesting, hmm. I hadn't thought about that
```

## #zrl-land · 2026-11-19 05:11:53 CET

[Open in Slack](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795061513336329?thread_ts=1795045121.671029&cid=C01FXNNF6F2)

```text
My initial reaction is that for the same reason contractors aren't eligible for this under their current contracts because it'd be double dipping, my initial reaction is that getting YSWS incentives for it would be double dipping.

How about we say this: You can work on this for YSWS. If you win it, the total value of all YSWS payout for all team members will be deducted from the final bounty. So if you get $200 in value from a YSWS, the payout would be $9,800 if you win. The way the YSWS value will be calculated will be the cost per hour the YSWS has in the Unified DB, so the YSWS value may be slightly higher than you expect and also includes stuff like in-person events like Fallen.
```

## #zrl-land · 2026-11-19 05:13:18 CET

[Open in Slack](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795061598707729?thread_ts=1795045121.671029&cid=C01FXNNF6F2)

```text
Yeah, basically <@U0BQJ11VAD7|will>
```

## #zrl-land · 2026-11-19 05:13:39 CET

[Open in Slack](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795061619745069?thread_ts=1795045121.671029&cid=C01FXNNF6F2)

```text
<@U056J6JURFF|sofia>: Basically yes, for Hackatime during the High Seas era. See the bullet point on that
```

## #zrl-land · 2026-11-19 05:15:54 CET

[Open in Slack](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795061754832879?thread_ts=1795045121.671029&cid=C01FXNNF6F2)

```text
<@U08TCSANHDX|1mon>: If you can figure out how to do that in a way that meets the requirements in the OP, absolutely! But the main thing I want to make sure that we do is that we don't penalize beginners with our systems. The point of Hack Club is learning. Someone going from 0 to 1 is just as valuable as someone going from 100 to 101. It's really important that we don't create a system that makes it impossible for beginners to win.

Also, the access you have to frontier AI models will dramatically impact your ability to make really high-quality projects. Nearly all of these amazing reverse engineering projects coming out on the web simply aren't possible if you're using open-source models. You have to use Opus 5.5 to do them.

And we don't want to create a system that's rigged to people who can afford expensive AI subscriptions out the gate. We want to reward learning and people putting in effort, which we believe if they do that, and they do that in a way that meets the trifecta that I laid out in my original post, they will eventually make great projects and become capable individuals.
```

## #zrl-land · 2026-11-19 05:17:30 CET

[Open in Slack](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795061850225609?thread_ts=1795045121.671029&cid=C01FXNNF6F2)

```text
I don't know. I think journaling is kind of right on the edge. The ideal system would be completely passive or as close to passive as possible. Voice notes are interesting to explore. I think a lot of that comes down to the UX and how fun and satisfying it is to use in and of itself for the purpose of self-improvement.
```

## #zrl-land · 2026-11-19 05:19:34 CET

[Open in Slack](https://hackclub.slack.com/archives/C01FXNNF6F2/p1795061974111769?thread_ts=1795045121.671029&cid=C01FXNNF6F2)

```text
And on journaling in general, journaling is absolutely valid for software per the YSWS requirements for the DB. Our only requirement is that we must log how many hours of productive struggle happened and we must have evidence that would stand up to an impartial third party outside of Hack Club to justify the hours logged.

But this bounty is for a time tracking system that happens passively, not to move all of software and AI to journaling.
```

## #hq · 2026-11-19 14:10:43 CET

[Open in Slack](https://hackclub.slack.com/archives/C0C78SG9L/p1795093843220999?thread_ts=1795045430.905499&cid=C0C78SG9L)

```text
Yes, you can use AI to develop it. The only requirement is that it meets all the requirements laid out in the original post!
```

## #bounty · 2026-11-21 18:43:39 CET

[Open in Slack](https://hackclub.slack.com/archives/C07MUPSKYUS/p1795283019021529?thread_ts=1795045228.133379&cid=C07MUPSKYUS)

```text
That's exactly the sort of behavior that we want to help people move beyond. If it feels like you've been productive for the full day, but you actually only had 45 minutes of productive struggle, that is actually really important for you to know because you're not going to be growing as a maker as quickly as you would like to.
```

## #hq · 2026-11-21 20:13:13 CET

[Open in Slack](https://hackclub.slack.com/archives/C0C78SG9L/p1795288393406019?thread_ts=1795045430.905499&cid=C0C78SG9L)

```text
No deadline. First to achieve it gets the bounty!
```

