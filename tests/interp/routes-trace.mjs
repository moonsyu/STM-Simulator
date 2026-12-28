// The CAN of older projects (Reserved pins) and the I2S amplifier example on the interpreter, with their code changed in
// many ways, in any version of the app: what they printed, noted and showed (feature 62 stage 7, feature 63 ③).
const CAN=family=>`#include "main.h"
#include <stdio.h>
CAN_HandleTypeDef hcan1;
int main(void) {
  HAL_Init();
  ${family==='STM32F103RB'?'__HAL_RCC_AFIO_CLK_ENABLE();__HAL_AFIO_REMAP_CAN1_2();':''}
  __HAL_RCC_CAN1_CLK_ENABLE();__HAL_RCC_GPIOB_CLK_ENABLE();
  GPIO_InitTypeDef pins={0};pins.Pin=GPIO_PIN_9${family==='STM32F103RB'?'':'|GPIO_PIN_8'};pins.Mode=GPIO_MODE_AF_PP;pins.Speed=GPIO_SPEED_FREQ_HIGH;${family==='STM32F103RB'?'':'pins.Alternate=GPIO_AF9_CAN1;'}HAL_GPIO_Init(GPIOB,&pins);
  ${family==='STM32F103RB'?'pins.Pin=GPIO_PIN_8;pins.Mode=GPIO_MODE_INPUT;pins.Pull=GPIO_NOPULL;HAL_GPIO_Init(GPIOB,&pins);':''}
  hcan1.Instance=CAN1;hcan1.Init.Prescaler=2;hcan1.Init.Mode=CAN_MODE_LOOPBACK;hcan1.Init.SyncJumpWidth=CAN_SJW_1TQ;hcan1.Init.TimeSeg1=CAN_BS1_13TQ;hcan1.Init.TimeSeg2=CAN_BS2_2TQ;
  printf("init %d\\n",HAL_CAN_Init(&hcan1));
  CAN_FilterTypeDef filter={0};filter.FilterMode=CAN_FILTERMODE_IDMASK;filter.FilterScale=CAN_FILTERSCALE_32BIT;filter.FilterFIFOAssignment=CAN_RX_FIFO0;filter.FilterActivation=ENABLE;
  filter.FilterIdHigh=0x123<<5;filter.FilterMaskIdHigh=0x7f0<<5;
  HAL_CAN_ConfigFilter(&hcan1,&filter);printf("start %d pclk %lu\\n",HAL_CAN_Start(&hcan1),HAL_RCC_GetPCLK1Freq());
  CAN_TxHeaderTypeDef header={0};header.StdId=0x11e;header.IDE=CAN_ID_STD;header.RTR=CAN_RTR_DATA;header.DLC=2;uint8_t tx[8]={0x53,0x54,3,4,5,6,7,8};uint32_t mailbox=0;
  while (1) {
    header.StdId++;tx[0]++;
    printf("free %lu ",HAL_CAN_GetTxMailboxesFreeLevel(&hcan1));printf("tx %d ",HAL_CAN_AddTxMessage(&hcan1,&header,tx,&mailbox));
    HAL_Delay(3);
    if(header.StdId&1)while(HAL_CAN_GetRxFifoFillLevel(&hcan1,CAN_RX_FIFO0)>0){CAN_RxHeaderTypeDef got={0};uint8_t b[8]={0};HAL_CAN_GetRxMessage(&hcan1,CAN_RX_FIFO0,&got,b);printf("rx %lx %lu %d %d t%lu ",got.StdId,got.DLC,b[0],b[1],got.Timestamp);}
    printf("err %lu\\n",HAL_CAN_GetError(&hcan1));
  }
}
`;
const CAN_CHANGES=[[],['CAN_MODE_LOOPBACK','CAN_MODE_NORMAL'],['Prescaler=2','Prescaler=0'],['CAN_BS1_13TQ','1'],['FilterActivation=ENABLE','FilterActivation=DISABLE'],['CAN_FILTERSCALE_32BIT','0'],['0x7f0<<5','0'],['DLC=2','DLC=0'],['DLC=2','DLC=8'],['DLC=2','DLC=9'],['StdId=0x11e','StdId=0x7fe'],['header.IDE=CAN_ID_STD','header.IDE=4'],['HAL_CAN_ConfigFilter(&hcan1,&filter);',''],['Instance=CAN1','Instance=SPI2'],['printf("init %d\\n",HAL_CAN_Init(&hcan1));',''],['GPIO_MODE_AF_PP','GPIO_MODE_OUTPUT_PP'],['HAL_Delay(3);','HAL_CAN_Stop(&hcan1);'],['HAL_CAN_Start(&hcan1)','0'],['header.StdId&1','header.StdId%5==0'],['__HAL_AFIO_REMAP_CAN1_2();','']];
const I2S_CHANGES=[[],['64,100','64,1'],['64,100','63,100'],['64,100','8,100'],['64,100','200,100'],['3000:-3000','30000:-29999'],['3000:-3000','0:0'],['frame%16)<8','frame%3)<1'],['samples[frame*2+1]=sample','samples[frame*2+1]=sample/3+1'],['PLLI2SN=192','PLLI2SN=100'],['I2S_AUDIOFREQ_16K','8000'],['GPIO_PIN_12|',''],['PeriphClockSelection=RCC_PERIPHCLK_I2S_APB1','PeriphClockSelection=0x20'],['if(HAL_I2S_Init(&hi2s)!=HAL_OK)Error_Handler();',''],['__HAL_RCC_SPI2_CLK_ENABLE();','__HAL_RCC_SPI2_CLK_ENABLE();HAL_RCC_MCOConfig(RCC_MCO1,RCC_MCO1SOURCE_HSI,RCC_MCODIV_1);'],['__HAL_RCC_SPI2_CLK_ENABLE();','HAL_RCC_MCOConfig(RCC_MCO1,1,RCC_MCODIV_1);']];
export const ROUTE_CASES=[...CAN_CHANGES.map(c=>['can','STM32F446RE',c]),...CAN_CHANGES.map(c=>['can','STM32F103RB',c]),...I2S_CHANGES.map(c=>['i2s','STM32F446RE',c]),['i2s','STM32F446RE',[],'0'],['i2s','STM32F446RE',[],'cut'],['can','STM32F446RE',[],'cut']];
export async function replayRoutes(load,[kind,family,[from,to]=[],wire]){
 const [{SimulationSession},{catalogExample},{portExampleToF1}]=await Promise.all(['session.js','catalog-examples.js','example-port.js'].map(f=>load(f)));
 let project=structuredClone(catalogExample(kind==='can'?'ref_can_transceiver_6':'ref_max98357a_9',()=>{}));
 if(family==='STM32F103RB')project=portExampleToF1(project);
 const type=kind==='can'?'catalog_can':'catalog_i2s';
 if(kind==='can'){project.code=CAN(family);const {mcu}=project;mcu.pins={...mcu.pins,PB8:{...mcu.pins.PB8,function:'Reserved'},PB9:{...mcu.pins.PB9,function:'Reserved'}};for(const id of ['CAN1','CAN2'])if(mcu.peripherals[id])mcu.peripherals[id].enabled=false;for(const pin of ['PA11','PA12','PB5','PB6'])if(/^CAN/.test(mcu.pins[pin]?.function))delete mcu.pins[pin];}
 if(from!==undefined){if(family==='STM32F446RE'&&from.includes('AFIO'))return ['no such text'];if(!project.code.includes(from))throw new Error('trace: '+from);project.code=project.code.replace(from,to);}
 if(wire==='cut')project.wires=project.wires.filter((_,i)=>i%3);
 const printed=[],notes=[],shown=[];let end;
 try{
  const session=new SimulationSession(project,{print:t=>printed.push(t),warn:t=>printed.push('! '+t),trace:e=>notes.push([e.micros,e.protocol,e.message]),error:e=>printed.push('E '+(e?.message??e))}),part=session.buses.project.components.find(p=>p.type===type);
  for(let t=0;t<=40;t+=4){const r=session.tick(t);if(part)shown.push([JSON.parse(JSON.stringify(part.catalogState??null)),r?.parts?.[part.id]?.on,r?.parts?.[part.id]?.powered,r?.parts?.[part.id]?.frequency]);}
  end=[session.runtime.microTime,[...(session.buses?.clocks??[])],session.runtime.error?.message];
 }catch(error){end=error.message;}
 return [printed.join(''),notes,...shown,end];
}
