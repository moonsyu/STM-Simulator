static uint32_t BM_pclk(uint32_t apb2) {
 uint32_t bits=(RCC->CFGR>>(apb2?13:10))&7U;
 return SystemCoreClock/(bits<4?1U:(1U<<(bits-3)));
}
static void BM_delay(uint32_t ms) {
 CoreDebug->DEMCR|=CoreDebug_DEMCR_TRCENA_Msk;DWT->CTRL|=DWT_CTRL_CYCCNTENA_Msk;
 while(ms--){uint32_t start=DWT->CYCCNT;while((uint32_t)(DWT->CYCCNT-start)<SystemCoreClock/1000U){}}
}
static uint32_t BM_wait(volatile uint32_t *reg,uint32_t mask) {
 uint32_t timeout=1000000;while(!(*reg&mask)&&--timeout){}return timeout!=0;
}
static int BM_spi(uint8_t value){
 if(!BM_wait(&SPI1->SR,SPI_SR_TXE))return -1;
 *(__IO uint8_t*)&SPI1->DR=value;
 if(!BM_wait(&SPI1->SR,SPI_SR_RXNE))return -1;
 return *(__IO uint8_t*)&SPI1->DR;
}
static int BM_i2cWait(uint32_t mask){
 uint32_t limit=1000000;while(!(I2C1->SR1&mask)&&--limit){if(I2C1->SR1&(I2C_SR1_AF|I2C_SR1_BERR|I2C_SR1_ARLO)){I2C1->SR1&=~(I2C_SR1_AF|I2C_SR1_BERR|I2C_SR1_ARLO);I2C1->CR1|=I2C_CR1_STOP;return 0;}}
 if(!limit)I2C1->CR1|=I2C_CR1_STOP;return limit!=0;
}
static int BM_i2cWrite(uint8_t address,const uint8_t *bytes,uint32_t count){
 uint32_t limit=1000000;while((I2C1->SR2&I2C_SR2_BUSY)&&--limit){}if(!limit)return 0;
 I2C1->CR1|=I2C_CR1_START;if(!BM_i2cWait(I2C_SR1_SB))return 0;
 I2C1->DR=address<<1;if(!BM_i2cWait(I2C_SR1_ADDR))return 0;(void)I2C1->SR2;
 for(uint32_t i=0;i<count;i++){if(!BM_i2cWait(I2C_SR1_TXE))return 0;I2C1->DR=bytes[i];}
 if(count&&!BM_i2cWait(I2C_SR1_BTF))return 0;I2C1->CR1|=I2C_CR1_STOP;return 1;
}
static int BM_i2cReadByte(uint8_t address){
 uint32_t limit=1000000;while((I2C1->SR2&I2C_SR2_BUSY)&&--limit){}if(!limit)return -1;
 I2C1->CR1&=~(I2C_CR1_ACK|I2C_CR1_POS);I2C1->CR1|=I2C_CR1_START;
 if(!BM_i2cWait(I2C_SR1_SB))return -1;I2C1->DR=(address<<1)|1;
 if(!BM_i2cWait(I2C_SR1_ADDR))return -1;
 uint32_t primask=__get_PRIMASK();__disable_irq();(void)I2C1->SR2;I2C1->CR1|=I2C_CR1_STOP;__set_PRIMASK(primask);
 if(!BM_i2cWait(I2C_SR1_RXNE))return -1;return I2C1->DR&255;
}