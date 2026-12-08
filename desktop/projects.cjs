// Where projects are made and which ones were open lately (feature 68): the start screen's list.
//   The default parent folder is <home>/STMSimulatorProjects (as IntelliJ's IdeaProjects); a parent the user picks is
//   remembered and is the default from then on. A new project's suggested name is the first free projectN there.
//   The folder a circuit file (.stm32lab) was last taken from is remembered too (`importDir`).
//   The recent list is kept in <userData>/projects.json: [{directory, name, board, openedAt}], newest first.
const fs=require('node:fs/promises'),path=require('node:path'),os=require('node:os');
const LIMIT=30,FOLDER='STMSimulatorProjects';
const same=(a,b)=>path.resolve(a).toLowerCase()===path.resolve(b).toLowerCase();

class Projects{
  /** `userData`: the app's data folder; `home`: the default parent's own parent (a test gives another). */
  constructor(userData,{home=os.homedir(),defaultParent}={}){this.file=path.join(userData,'projects.json');this.fallback=defaultParent||path.join(home,FOLDER);this.state=null;this.writing=Promise.resolve();}
  async load(){
    if(this.state)return this.state;
    let data={};try{data=JSON.parse(await fs.readFile(this.file,'utf8'));}catch{/* no list yet, or one that cannot be read: start empty */}
    const recent=Array.isArray(data.recent)?data.recent.filter(r=>r&&typeof r.directory==='string'&&path.isAbsolute(r.directory)).slice(0,LIMIT).map(r=>({directory:r.directory,name:String(r.name??path.basename(r.directory)).slice(0,120),board:String(r.board??'').slice(0,60),openedAt:Number.isFinite(r.openedAt)?r.openedAt:0})):[];
    this.state={parent:typeof data.parent==='string'&&path.isAbsolute(data.parent)?data.parent:null,importDir:typeof data.importDir==='string'&&path.isAbsolute(data.importDir)?data.importDir:null,recent};return this.state;
  }
  store(){const text=JSON.stringify(this.state,null,2)+'\n';this.writing=this.writing.catch(()=>{}).then(async()=>{await fs.mkdir(path.dirname(this.file),{recursive:true});const temp=this.file+'.tmp';await fs.writeFile(temp,text,'utf8');await fs.rename(temp,this.file);});return this.writing;}
  flush(){return this.writing.catch(()=>{});}
  /** The folder new projects go into: the one the user picked last, else the default. */
  async parent(){return (await this.load()).parent||this.fallback;}
  async setParent(directory){if(typeof directory!=='string'||!path.isAbsolute(directory))throw new Error('프로젝트를 만들 폴더를 확인하세요.');(await this.load()).parent=same(directory,this.fallback)?null:directory;await this.store();}
  /** Whether `directory` is a parent the app offers itself (the default, or the remembered one). */
  async knownParent(directory){return typeof directory==='string'&&(same(directory,this.fallback)||same(directory,await this.parent()));}
  /** Where the "circuit file" window opens: the folder a file was last taken from, while it is still there. With none
   *  the window is given no folder, so Windows opens the one this app used last (else Documents). */
  async importFolder(){const dir=(await this.load()).importDir;if(!dir)return undefined;return await fs.stat(dir).then(s=>s.isDirectory(),()=>false)?dir:undefined;}
  async setImportFolder(directory){if(typeof directory!=='string'||!path.isAbsolute(directory))return;const s=await this.load();if(s.importDir===directory)return;s.importDir=directory;await this.store();}
  /** The first name of project1, project2 … that is not there yet in `parent`. */
  async freeName(parent){let names=[];try{names=(await fs.readdir(parent)).map(n=>n.toLowerCase());}catch{/* the folder is made with the first project */}for(let n=1;n<10000;n++)if(!names.includes('project'+n))return 'project'+n;return 'project';}
  /** What the "new project" window starts with. */
  async defaults(){const parent=await this.parent();return {parent,name:await this.freeName(parent),separator:path.sep};}
  /** A project was made or opened: it goes to the top of the list. */
  async record(directory,{name,board}={}){
    const s=await this.load();s.recent=[{directory,name:String(name||path.basename(directory)).slice(0,120),board:String(board||'').slice(0,60),openedAt:Date.now()},...s.recent.filter(r=>!same(r.directory,directory))].slice(0,LIMIT);await this.store();
  }
  async forget(directory){const s=await this.load();s.recent=s.recent.filter(r=>!same(r.directory,directory));await this.store();}
  async has(directory){return typeof directory==='string'&&(await this.load()).recent.some(r=>same(r.directory,directory));}
  /** The list for the start screen: each with whether its folder is still a project. */
  async recent(){
    const s=await this.load();
    return Promise.all(s.recent.map(async r=>({...r,exists:await fs.stat(path.join(r.directory,'stm-project.json')).then(x=>x.isFile(),()=>false)})));
  }
}
module.exports={Projects,FOLDER};
