import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, resolve, sep } from "node:path";
import { chromium } from "playwright";

// Synthetic UI contracts only. Real database and authorization flows are tested by Rust integration tests.
const root = resolve("dist");
const mime: Record<string, string> = { ".html":"text/html", ".js":"application/javascript", ".css":"text/css", ".json":"application/json", ".svg":"image/svg+xml", ".woff2":"font/woff2", ".png":"image/png" };
const server = createServer(async (req,res) => {
  try {
    let name=decodeURIComponent(new URL(req.url ?? "/", "http://localhost").pathname);
    if (name.endsWith("/")) name+="index.html";
    const file=resolve(root, "."+name);
    if (!file.startsWith(root+sep)) {res.writeHead(403).end();return;}
    const data=await readFile(file);
    res.writeHead(200,{"content-type":mime[extname(file)]??"application/octet-stream"}).end(data);
  } catch {res.writeHead(404).end();}
});
await new Promise<void>((done)=>server.listen(0,"127.0.0.1",done));
const address=server.address();
assert.ok(address && typeof address!=="string");
const origin=`http://127.0.0.1:${address.port}`;
const browser=await chromium.launch({headless:true,...(process.env.PLAYWRIGHT_EXECUTABLE_PATH?{executablePath:process.env.PLAYWRIGHT_EXECUTABLE_PATH}:{}),args:["--no-sandbox"]});
const context=await browser.newContext({viewport:{width:1440,height:1000}});
const page=await context.newPage();
const errors:string[]=[];
page.on("pageerror",e=>errors.push(e.message));
const buckets={human_only_s:60,human_agent_s:120,agent_only_s:60,unknown_s:30,observed_s:270};
const today="2026-11-28";
const projectId="project:v1:"+"a".repeat(64);
let projectSettings={project:projectId,display_name:"Rocket",repo_url:null as string|null,hidden:true};
const dashboard={
 project_labels:{[projectId]:"Rocket"},
 generated_at:1795824000,range:{start_date:"2026-01-01",end_date:today,timezone:"UTC"},
 today:{date:today,counted_s:180,agent_s:180,together_s:120,buckets},
 week:{counted_s:180,agent_s:180},all_time_counted_s:180,streak_days:1,
 days:[{date:today,counted_s:180,agent_s:180,together_s:120,buckets}],
 history:[{date:today,hour:10,project:projectId,language:"Rust",editor:"VS Code",os:"linux",kind:"editing",counted_s:180,agent_s:180,together_s:120,buckets}],
 projects:[{name:projectId,seconds:180,agent_s:180}],classes:[{id:"editing",seconds:180}],languages:[{name:"Rust",seconds:180}],
 today_spans:[{start_h:10,end_h:10.05,class:"editing",project:projectId}],
 today_detail:{you:null,agent:[{start_h:10.0166666667,end_h:10.0666666667}],projects:[{name:projectId,seconds:180,agent_s:180}]},
 devices:[{id:1,name:"Test laptop",os:"linux",version:"0.1.19",online:true,last_seen_s_ago:2,events:20,focus_backend:"x11",idle_backend:"x11"}],
 buckets,
};
const me={user:{username:"test-builder",display_name:"Test Builder",avatar:null,role:"reviewer",timezone:"UTC",is_public:true},csrf:"synthetic-csrf"};
let packet:any=null;
let retention=365;
let submitted=false;
let revoked=false;
let renamed=false;
const respond=(route:any,value:unknown)=>route.fulfill({status:200,contentType:"application/json",body:JSON.stringify(value)});
await page.route("**/me/live",route=>route.fulfill({status:200,contentType:"text/event-stream",body:"event: snapshot\ndata: {}\n\n"}));
await page.route("**/settings/devices/rename",async route=>{
 const form=new URLSearchParams(route.request().postData()??"");
 assert.equal(form.get("csrf"),me.csrf);assert.equal(form.get("name"),"New laptop");
 renamed=true;await respond(route,{});
});
await page.route("**/api/**",async route=>{
 const url=new URL(route.request().url()),path=url.pathname;
 const post=route.request().method()==="POST";
 const data=post?route.request().postDataJSON():{};
 if(post)assert.equal(data.csrf,me.csrf);
 if(path==="/api/app/me")return respond(route,me);
 if(path==="/api/app/dashboard")return respond(route,dashboard);
 if(path==="/api/app/project-settings"){
  if(post){assert.equal(data.project,projectId);projectSettings={project:data.project,display_name:data.display_name,repo_url:data.repo_url,hidden:data.hidden};dashboard.project_labels[projectId]=data.display_name;}
  return respond(route,projectSettings);
 }
 if(path==="/api/app/project")return respond(route,{name:projectId,display_name:projectSettings.display_name,repo_url:projectSettings.repo_url,hidden:projectSettings.hidden,first_seen:1795820000,last_seen:1795824000,total_counted_s:180,week_counted_s:180,week_agent_s:180,commit_count:0,days:dashboard.days,classes:dashboard.classes,languages:dashboard.languages,commits:[],buckets});
 if(path==="/api/app/privacy"){
  if(post)retention=data.retention_days;
  return respond(route,{retention_days:retention,choices:[30,90,180,365],retained_from:null,description:"Routine history expires; 48 hours of boundary metadata support replay."});
 }
 if(path==="/api/app/evidence"&&!post)return respond(route,{packets:packet?[packet]:[]});
 if(path==="/api/app/evidence/preview"){
  assert.equal(data.project,projectId);assert.equal(data.reviewer_username,"reviewer");
  packet={id:"packet-test",project:data.project,start:data.start,end:data.end,status:"draft",created_at:1795824000,submitted_at:null,expires_at:1798416000,reviewer_username:"reviewer",program_slug:null,snapshot_hash:"abc123",snapshot:{accounting:{buckets},counted_s:180,commits:[],limitations:["Timing does not prove learning."]},decision:null};
  return respond(route,{packet});
 }
 if(path==="/api/app/evidence/packet-test/submit"){assert.equal(data.expected_hash,"abc123");submitted=true;packet={...packet,status:"submitted"};return respond(route,{packet});}
 if(path==="/api/app/evidence/packet-test/revoke"){revoked=true;packet={...packet,status:"revoked"};return respond(route,{packet});}
 if(path==="/api/app/evidence/packet-test")return respond(route,{packet});
 if(path==="/api/app/acceptance")return respond(route,{records:[],totals:{weighted_projects:0,accepted_seconds:0,accepted_hours:0,confirmed_records:0},coverage:"confirmed_records_in_this_service_only",counting_rule_status:"unverified"});
 throw new Error("Unexpected API request "+path);
});

const visit=async(path:string,heading:string)=>{
 await page.goto(origin+path);await page.getByRole("heading",{name:heading,exact:true}).waitFor();
 await page.waitForTimeout(150);
 assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=window.innerWidth+1),true,"Page overflow: "+path);
};
try {
 await visit("/app/","Your day, seen twice");
 await page.getByText("Unknown · excluded",{exact:true}).waitFor();
 await visit("/app/?view=trends","Trends");
 await page.getByRole("heading",{name:"Observed time in this range",exact:true}).waitFor();
 await visit("/app/?view=projects","Projects");
 await visit("/app/?view=habits","Habits");
 await visit("/app/?view=tools","Languages and tools");
 await visit("/app/project/?name="+encodeURIComponent(projectId),"Rocket");
 await page.getByLabel("Readable project label (optional)",{exact:true}).fill("Moon rocket");
 await page.getByLabel("GitHub repository URL (optional)",{exact:true}).fill("https://github.com/example/rocket");
 await page.getByRole("checkbox",{name:/Show this project's label/}).check();
 assert.equal(await page.getByRole("button",{name:"Save project preferences",exact:true}).isEnabled(),false);
 await page.getByRole("checkbox",{name:/Save these identifiers to my account/}).check();
 await page.getByRole("button",{name:"Save project preferences",exact:true}).click();
 await page.getByRole("heading",{name:"Moon rocket",exact:true}).waitFor();
 await page.getByText("Project identity and sharing preferences saved.",{exact:true}).waitFor();
 assert.equal(projectSettings.hidden,false);assert.equal(projectSettings.repo_url,"https://github.com/example/rocket");
 await visit("/app/computers/","Your computers");
 await page.getByLabel("Computer name",{exact:true}).fill("New laptop");
 await page.getByRole("button",{name:"Rename",exact:true}).click();
 await page.getByText("Name saved.",{exact:true}).waitFor();
 assert.ok(renamed);
 await visit("/app/privacy/","Privacy & your account");
 await page.getByLabel("Keep routine history",{exact:true}).selectOption("90");
 assert.equal(await page.getByRole("button",{name:"Save retention preference",exact:true}).isEnabled(),false);
 await page.getByRole("checkbox").check();
 await page.getByRole("button",{name:"Save retention preference",exact:true}).click();
 await page.getByText("Retention preference saved.",{exact:false}).waitFor();
 assert.equal(retention,90);
 await visit("/app/evidence/","Share evidence, on your terms");
 await page.getByLabel("Project identifier",{exact:true}).fill(projectId);
 await page.getByLabel("From",{exact:true}).fill("2026-11-27T10:00");
 await page.getByLabel("Until",{exact:true}).fill("2026-11-27T11:00");
 await page.getByLabel("Reviewer username",{exact:true}).fill("reviewer");
 await page.getByRole("button",{name:"Preview exact evidence",exact:true}).click();
 await page.getByText("Snapshot digest",{exact:true}).waitFor();
 assert.equal(await page.getByRole("button",{name:"Submit this snapshot",exact:true}).isEnabled(),false);
 await page.getByRole("checkbox").check();
 await page.getByRole("button",{name:"Submit this snapshot",exact:true}).click();
 await page.getByText("Submitted. Only the selected recipients",{exact:false}).waitFor();
 assert.ok(submitted);
 await page.getByRole("checkbox").check();
 await page.getByRole("button",{name:"Revoke recipient access",exact:true}).click();
 await page.getByText("Access revoked.",{exact:false}).waitFor();assert.ok(revoked);
 await page.getByRole("tab",{name:"Accepted records",exact:true}).click();
 await page.getByText("No acceptance records have been entered",{exact:true}).waitFor();
 await visit("/app/setup/","Connect a computer");
 for(const path of ["/app/","/app/?view=trends","/app/privacy/","/app/evidence/","/app/setup/","/app/project/?name="+encodeURIComponent(projectId)]){
  await page.setViewportSize({width:390,height:844});await page.goto(origin+path);
  await page.waitForTimeout(350);
  assert.equal(await page.evaluate(()=>document.documentElement.scrollWidth<=window.innerWidth+1),true,"Mobile overflow: "+path);
 }
 await page.goto(origin+"/app/evidence/");
 await page.getByRole("heading",{name:"Share evidence, on your terms"}).waitFor();
 await page.waitForTimeout(1700);
 await page.screenshot({path:process.env.PARALLAX_SCREENSHOT_PATH??"test-results/evidence-mobile.png",fullPage:true});
 await page.setViewportSize({width:1440,height:1000});await page.goto(origin+"/app/");
 await page.getByRole("heading",{name:"Your day, seen twice"}).waitFor();
 await page.waitForTimeout(1700);
 await page.screenshot({path:"test-results/dashboard-desktop.png",fullPage:true});
 assert.deepEqual(errors,[]);
 console.log("Browser smoke passed: live-contract dashboard views, explicit project naming/sharing, device rename, explicit retention, evidence preview/submit/revoke, accepted empty state, desktop/mobile overflow, no browser exceptions.");
} finally {await context.close();await browser.close();await new Promise<void>(done=>server.close(()=>done()));}

